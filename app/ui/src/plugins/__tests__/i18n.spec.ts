import { describe, expect, it } from 'rstack/test';

import { resolveLocale } from '../i18n';

describe('resolveLocale', () => {
  it.each([
    ['en-US', 'en'],
    ['ja', 'ja'],
    ['ja-JP', 'ja'],
    ['fr-FR', 'en'],
    ['zh-CN', 'en'],
    ['', 'en']
  ])('maps %s to %s', (language, expected) => {
    expect(resolveLocale(language)).toBe(expected);
  });
});
