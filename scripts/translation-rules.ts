/** A Japanese character: kana, kanji, or the long vowel mark. */
const JAPANESE = String.raw`[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}ー]`;

/** Matches text that contains Japanese. */
const JAPANESE_PATTERN = new RegExp(JAPANESE, 'u');

/** Matches a space between Japanese text and an ASCII word, inline code or a link. */
const SPACING_PATTERN = new RegExp(
  String.raw`${JAPANESE} +[A-Za-z0-9\x60$[(]|[A-Za-z0-9\x60$\])] +${JAPANESE}`,
  'u'
);

/** Matches half-width punctuation, or half-width katakana punctuation, in Japanese text. */
const PUNCTUATION_PATTERN = new RegExp(String.raw`${JAPANESE}[,.](?=\s|$|${JAPANESE})|[｡､]`, 'u');

/** Matches a fenced code block. Group 2 is the language. */
const FENCE_PATTERN = /^[ \t]*(`{3,}|~{3,})([^\n`]*)\n[\s\S]*?^[ \t]*\1[ \t]*$/gm;

/** Matches inline code. */
const INLINE_CODE_PATTERN = /(`+)(?!`)(.+?)(?<!`)\1(?!`)/g;

/** Matches `{{name}}`, `{name}`, `{0}`, `{'literal'}`, `{ $name }` and `%s` or `%1$s`. */
const PLACEHOLDER_PATTERN =
  /\{\{\s*[$\w.-]+\s*\}\}|\{\s*(?:'[^']*'|[$\w.-]+)\s*\}|%(?:\d+\$)?[sdif](?![A-Za-z])/g;

/** Matches a vue-i18n linked message, such as `@:app.title` or `@.lower:app.title`. */
const LINKED_MESSAGE_PATTERN = /@(?:\.\w+)?:(?:\([\w.-]+\)|[\w-]+(?:\.[\w-]+)*)/g;

/** General rules and term entries read from TRANSLATION.md. */
export interface Guidelines {
  /** Everything above the "Terms" heading. */
  general: string;
  /** One entry for each `###` heading below "Terms". */
  terms: { spellings: string[]; text: string }[];
}

/**
 * Split TRANSLATION.md into the general rules and the term entries.
 *
 * @param markdown Content of TRANSLATION.md.
 * @returns The parsed guidelines.
 * @throws {Error} If the "Terms" section is missing or has no entries.
 */
export const parseGuidelines = (markdown: string): Guidelines => {
  const [general = '', termSection = ''] = markdown.split(/^## Terms[ \t]*$/m);
  const terms = termSection
    .split(/^### /m)
    .slice(1)
    .map(entry => ({
      spellings: entry.split('\n', 1)[0].trim().split(' / '),
      text: `### ${entry.trim()}`
    }));
  if (terms.length === 0) {
    throw new Error('TRANSLATION.md has no "## Terms" section with "###" entries.');
  }
  return { general: general.trim(), terms };
};

/**
 * Test whether a text contains a term.
 *
 * ASCII letters and digits need a word boundary; Japanese has none, so it matches anywhere.
 *
 * @param text Text to search.
 * @param term Spelling to look for, in any case.
 * @returns `true` if the term occurs.
 * @example
 * containsTerm('ファイルを保存する', '保存'); // true
 */
export const containsTerm = (text: string, term: string): boolean => {
  const escaped = term.replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`);
  const start = /^[A-Za-z0-9]/.test(term) ? '(?<![A-Za-z0-9])' : '';
  const end = /[A-Za-z0-9]$/.test(term) ? '(?![A-Za-z0-9])' : '';
  return new RegExp(start + escaped + end, 'i').test(text);
};

/**
 * Collect the general rules and the term entries that apply to a source text.
 *
 * @param markdown Content of TRANSLATION.md.
 * @param sourceText Text to be translated.
 * @returns Markdown with the rules to follow.
 */
export const getTranslationContext = (markdown: string, sourceText: string): string => {
  const { general, terms } = parseGuidelines(markdown);
  const matched = terms.filter(({ spellings }) =>
    spellings.some(spelling => containsTerm(sourceText, spelling))
  );
  const entries = matched.map(({ text }) => text).join('\n\n');
  return `${general}\n\n## Matching Terms\n\n${entries || 'None. Follow the general rules.'}`;
};

/**
 * List all matches of a pattern.
 *
 * @param text Text to search.
 * @param pattern Global pattern.
 * @param pick Turns a match into the value to compare; the whole match by default.
 * @returns The values in order of appearance.
 */
const collect = (
  text: string,
  pattern: RegExp,
  pick: (match: RegExpMatchArray) => string = match => match[0]
): string[] => Array.from(text.matchAll(pattern), pick);

/**
 * Describe the difference between two lists, ignoring the order.
 *
 * @param label Name of the compared items.
 * @param source Items of the source text.
 * @param target Items of the translation.
 * @returns A message, or an empty list if both hold the same items.
 */
const compareItems = (label: string, source: string[], target: string[]): string[] => {
  const extra = [...target];
  const missing = source.filter(item => {
    const index = extra.indexOf(item);
    if (index >= 0) extra.splice(index, 1);
    return index < 0;
  });
  const parts = [
    missing.length > 0 && `missing ${missing.join(', ')}`,
    extra.length > 0 && `unexpected ${extra.join(', ')}`
  ].filter(Boolean);
  return parts.length > 0 ? [`${label}: ${parts.join('; ')}`] : [];
};

/**
 * Describe the difference between two sequences, including the order.
 *
 * @param label Name of the compared sequence.
 * @param source Sequence of the source text.
 * @param target Sequence of the translation.
 * @returns A message, or an empty list if they are equal.
 */
const compareSequence = (label: string, source: string[], target: string[]): string[] =>
  source.join('\n') === target.join('\n')
    ? []
    : [
        `${label} differ: source has ${source.length} (${source.join(' ')}), translation has ${target.length} (${target.join(' ')})`
      ];

/**
 * Break a text into the parts that a translation must preserve.
 *
 * @param text Markdown or UI text.
 * @returns The prose without code, and the structural elements.
 */
const analyze = (text: string) => {
  const fences = collect(text, FENCE_PATTERN, match => match[2].trim() || 'plain');
  const withoutFences = text.replace(FENCE_PATTERN, '');
  const prose = withoutFences.replace(INLINE_CODE_PATTERN, '');
  return {
    withoutFences,
    fences,
    inlineCode: collect(withoutFences, INLINE_CODE_PATTERN, match => `\`${match[2].trim()}\``),
    placeholders: collect(prose, PLACEHOLDER_PATTERN, match => match[0].replace(/\s+/g, '')),
    linkedMessages: collect(prose, LINKED_MESSAGE_PATTERN),
    headings: collect(prose, /^(#{1,6})[ \t]/gm, match => match[1]),
    listItems: collect(prose, /^[ \t]*(?:[-*+]|\d+\.)[ \t]/gm, () => 'item'),
    tableRows: collect(prose, /^[ \t]*\|.*\|[ \t]*$/gm, () => 'row'),
    callouts: collect(prose, /^:::[ \t]*(\w+)/gm, match => match[1]),
    // The anchor follows the translated heading, so only the target before it is compared.
    links: collect(withoutFences, /\]\(([^)\s#]*)[^)]*\)/g, match => match[1] || '#'),
    pluralForms: text.includes('\n') ? 1 : prose.split(' | ').length
  };
};

/**
 * Check the style rules for Japanese: no spaces around ASCII words, full-width punctuation.
 *
 * @param text Translation without fenced code blocks.
 * @returns One message for each line that breaks a rule.
 */
const lintJapanese = (text: string): string[] =>
  text.split('\n').flatMap(line => {
    // Keep the backticks so that spaces next to inline code are found, but not its content.
    const visible = line.replace(INLINE_CODE_PATTERN, '`x`');
    const errors: string[] = [];
    if (SPACING_PATTERN.test(visible)) {
      errors.push(`Space between Japanese and ASCII text: ${line.trim()}`);
    }
    if (PUNCTUATION_PATTERN.test(visible)) {
      errors.push(`Half-width punctuation in Japanese text: ${line.trim()}`);
    }
    return errors;
  });

/**
 * Compare a translation with its source.
 *
 * The result does not tell whether the meaning is right.
 *
 * @param sourceText Original UI text or Markdown.
 * @param translatedText Translation of the same text.
 * @returns The problems found; empty if there are none.
 * @example
 * lintTranslation('Hi {name}', 'こんにちは'); // ['Placeholders: missing {name}']
 */
export const lintTranslation = (sourceText: string, translatedText: string): string[] => {
  if (sourceText.trim() && !translatedText.trim()) return ['The translation is empty.'];

  const source = analyze(sourceText);
  const target = analyze(translatedText);
  const errors: string[] = [];

  // Plural forms repeat placeholders, and Japanese merges the forms into one.
  const isPlural = source.pluralForms > 1;
  const items = (values: string[]) => (isPlural ? [...new Set(values)] : values);
  if (isPlural && target.pluralForms !== 1 && target.pluralForms !== source.pluralForms) {
    errors.push(
      `Plural forms: expected 1 or ${source.pluralForms}, but the translation has ${target.pluralForms}`
    );
  }

  errors.push(
    ...compareItems('Placeholders', items(source.placeholders), items(target.placeholders)),
    ...compareItems('Linked messages', items(source.linkedMessages), items(target.linkedMessages)),
    ...compareItems('Inline code', source.inlineCode, target.inlineCode),
    ...compareItems('Link targets', source.links, target.links),
    ...compareSequence('Headings', source.headings, target.headings),
    ...compareSequence('Code blocks', source.fences, target.fences),
    ...compareSequence('Callouts', source.callouts, target.callouts)
  );
  if (source.listItems.length !== target.listItems.length) {
    errors.push(
      `List items: ${source.listItems.length} in source, ${target.listItems.length} in translation`
    );
  }
  if (source.tableRows.length !== target.tableRows.length) {
    errors.push(
      `Table rows: ${source.tableRows.length} in source, ${target.tableRows.length} in translation`
    );
  }
  if (JAPANESE_PATTERN.test(translatedText)) {
    errors.push(...lintJapanese(target.withoutFences));
  }
  return errors;
};
