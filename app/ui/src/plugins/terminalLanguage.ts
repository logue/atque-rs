import {
  HighlightStyle,
  LanguageSupport,
  StreamLanguage,
  type StringStream,
  syntaxHighlighting
} from '@codemirror/language';
import { Tag } from '@lezer/highlight';

/** Lines that start a terminal or end one. */
const TERMINAL = /^#(?:END)?TERMINAL(?=[ \t]|$)/;
/** Lines that start a group. */
const GROUP =
  /^#(?:LOGON|UNFINISHED|FINISHED|FAILED|INFORMATION|END|INTERLEVEL TELEPORT|INTRALEVEL TELEPORT|CHECKPOINT|SOUND|MOVIE|TRACK|PICT|LOGOFF|CAMERA|STATIC|TAG)(?=[ \t]|$)/;
/** Codes that turn a style on (upper case) or off, and those for colors. */
const CODE = /^\$(?:[BbIiUu]|C[0-7])/;

/** Style of underlined text, which has no standard tag. */
const underlined = Tag.define();
/** Styles of the codes `$C0` to `$C7`. */
const colorCodes = Array.from({ length: 8 }, () => Tag.define());

/** What the lines before leave behind. */
type State = {
  /** Whether the rest of the line belongs to a directive */
  isDirective: boolean;
  bold: boolean;
  italic: boolean;
  underline: boolean;
};

/**
 * Reads a style or color code.
 *
 * Codes can follow each other in any order, and need no counterpart.
 *
 * @param code The code, such as `$B`.
 * @param state State to change.
 * @returns Name of the style of the code itself.
 */
const applyCode = (code: string, state: State) => {
  const name = code[1]!;
  if (name === 'C') return `color${code[2]}`;
  const isOn = name === name.toUpperCase();
  if (name === 'B' || name === 'b') state.bold = isOn;
  else if (name === 'I' || name === 'i') state.italic = isOn;
  else state.underline = isOn;
  return 'annotation';
};

/**
 * Reads the next part of a line.
 *
 * @param stream The line.
 * @param state State at this place.
 * @returns Names of the styles, or null for plain text.
 */
const token = (stream: StringStream, state: State): string | null => {
  if (stream.sol()) {
    state.isDirective = false;
    if (stream.peek() === ';') {
      stream.skipToEnd();
      return 'lineComment';
    }
    const isTerminal = stream.match(TERMINAL);
    if (isTerminal || stream.match(GROUP)) {
      Object.assign(state, { isDirective: true, bold: false, italic: false, underline: false });
      return isTerminal ? 'keyword' : 'controlKeyword';
    }
  }
  if (state.isDirective) {
    if (stream.match(/^-?\d+/)) return 'number';
    if (stream.match(/^(?:RIGHT|CENTER)(?=[ \t]|$)/)) return 'modifier';
    stream.next();
    return null;
  }
  const code = stream.match(CODE);
  if (code) return applyCode((code as RegExpMatchArray)[0], state);
  // Up to the next `$`. One that is not a code is plain text.
  stream.next();
  stream.match(/^[^$]+/);
  const styles = [
    state.bold && 'strong',
    state.italic && 'emphasis',
    state.underline && 'underlined'
  ].filter(Boolean);
  return styles.join(' ') || null;
};

/** The format of `.term.txt` files. */
export const terminalLanguage = StreamLanguage.define<State>({
  name: 'marathon-terminal',
  startState: () => ({ isDirective: false, bold: false, italic: false, underline: false }),
  token,
  tokenTable: {
    underlined,
    ...Object.fromEntries(colorCodes.map((tag, index) => [`color${index}`, tag]))
  },
  // Prose and ASCII art have single brackets and quotes.
  languageData: { closeBrackets: { brackets: [] } }
});

/**
 * Returns black or white, whichever is easier to read on a color.
 *
 * @param color The background as `#rrggbb`.
 * @returns Color for the text.
 */
const readableOn = (color: string) => {
  const [red, green, blue] = [1, 3, 5].map(
    start => (parseInt(color.slice(start, start + 2), 16) / 255) ** 2.2
  );
  const luminance = 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!;
  // Here the contrast to black and to white is the same.
  return luminance > 0.179 ? '#000000' : '#ffffff';
};

/**
 * Highlights the text of terminals.
 *
 * Text is bold, italic or underlined as in the game. Color codes have their
 * color as background, because not all of them can be read on the editor's.
 *
 * @param colors Colors of `$C0` to `$C7` as `#rrggbb`.
 * @returns The language for the editor. A theme styles everything else.
 */
export const terminal = (colors: readonly string[]) =>
  new LanguageSupport(
    terminalLanguage,
    syntaxHighlighting(
      HighlightStyle.define([
        { tag: underlined, textDecoration: 'underline' },
        ...colorCodes.flatMap((tag, index) => {
          const color = colors[index];
          return color
            ? [
                {
                  tag,
                  backgroundColor: color,
                  color: readableOn(color),
                  outline: '1px solid var(--cds-border-subtle-01)'
                }
              ]
            : [];
        })
      ])
    )
  );
