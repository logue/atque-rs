import { describe, expect, it } from 'rstack/test';

import { ensureSyntaxTree } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { highlightTree, tagHighlighter, tags } from '@lezer/highlight';

import { terminal } from '../terminalLanguage';

/** Names for the styles that the test looks at. */
const names = tagHighlighter([
  { tag: tags.lineComment, class: 'comment' },
  { tag: tags.keyword, class: 'terminal' },
  { tag: tags.controlKeyword, class: 'group' },
  { tag: tags.number, class: 'number' },
  { tag: tags.modifier, class: 'modifier' },
  { tag: tags.annotation, class: 'code' },
  { tag: tags.strong, class: 'bold' },
  { tag: tags.emphasis, class: 'italic' }
]);

/** Returns the parts of a text that have a style. */
const highlight = (doc: string) => {
  const state = EditorState.create({ doc, extensions: terminal([]) });
  const parts: [string, string][] = [];
  highlightTree(ensureSyntaxTree(state, doc.length, 5000)!, names, (from, to, style) =>
    parts.push([doc.slice(from, to), style])
  );
  return parts;
};

describe('terminalLanguage', () => {
  it('recognizes directives only at the start of a line', () => {
    expect(highlight('; note\n#TERMINAL 0\n#PICT 604 RIGHT\n#PICTURE 1\n a #PICT 1\n')).toEqual([
      ['; note', 'comment'],
      ['#TERMINAL', 'terminal'],
      ['0', 'number'],
      ['#PICT', 'group'],
      ['604', 'number'],
      ['RIGHT', 'modifier']
    ]);
  });

  it('accepts codes in any order and without an end', () => {
    expect(highlight('$C1$Bbold$C2Red$b plain $Iあ')).toEqual([
      ['$B', 'code'],
      ['bold', 'bold'],
      ['Red', 'bold'],
      ['$b', 'code'],
      ['$I', 'code'],
      ['あ', 'italic']
    ]);
  });

  it('continues styles on the next line, but not in the next group', () => {
    expect(highlight('$Bone\ntwo\n#INFORMATION\nthree')).toEqual([
      ['$B', 'code'],
      ['one', 'bold'],
      ['two', 'bold'],
      ['#INFORMATION', 'group']
    ]);
  });

  it('leaves other dollar signs alone', () => {
    expect(highlight('5$ $C9 $x $$')).toEqual([]);
  });
});
