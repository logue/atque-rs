import { createI18n } from 'vue-i18n';

// YAML files are compiled at build time by @intlify/unplugin-vue-i18n.
import en from '@/locales/en.yaml';
import ja from '@/locales/ja.yaml';

/**
 * Converts a browser/OS language tag into a locale key of this app.
 *
 * @param language BCP 47 language tag, such as `ja-JP`.
 * @returns Locale key: `ja` for Japanese, `en` for any other language.
 */
export const resolveLocale = (language: string): 'en' | 'ja' =>
  /^ja(?:-|$)/i.test(language) ? 'ja' : 'en';

/** Vue I18n instance. */
export const i18n = createI18n({
  legacy: false,
  globalInjection: true,
  locale: resolveLocale(navigator.language),
  fallbackLocale: 'en',
  messages: { en, ja }
});
