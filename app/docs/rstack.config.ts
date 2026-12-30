import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { parseEnv } from 'node:util';

import { define } from 'rstack';

import { pluginFullerene } from '@c60/rspress';
import { remarkTreeCodeView } from '@c60/rspress/experimental/remark-tree-view';

/** Resolves the file path of a package export. */
const require = createRequire(import.meta.url);

/** Application settings shared with the app through the root app.env file. */
const appConfig = parseEnv(readFileSync(new URL('../../app.env', import.meta.url), 'utf-8'));

/** Site title and top page title. */
const title = appConfig.DOCS_TITLE ?? appConfig.PUBLIC_APP_NAME ?? 'Atque-rs';

/**
 * Documentation site (Rspress).
 *
 * `DOCS_BASE` is the public path of the deployed site, such as `/my-app/`.
 *
 * @see {@link https://rspress.rs/api/config/config-basic | Rspress Config}
 */
define.doc({
  root: 'content',
  base: process.env.DOCS_BASE ?? '/',
  outDir: 'dist',
  title,
  description: appConfig.APP_DESCRIPTION,
  icon: '/favicon.ico',
  lang: 'en',
  locales: [
    { lang: 'en', label: 'English' },
    { lang: 'ja', label: '日本語' }
  ],
  route: {
    exclude: ['components/**'],
    // Links to a translated page open that page, whatever the browser's language is.
    localeRedirect: 'only-default-lang'
  },
  plugins: [pluginFullerene()],
  // Shows `tree` code fences as directory trees (experimental in @c60/rspress).
  markdown: {
    remarkPlugins: [remarkTreeCodeView],
    globalComponents: [require.resolve('@c60/rspress/experimental/tree-code-view')]
  },
  themeConfig: {
    socialLinks: appConfig.PUBLIC_PROJECT_URL
      ? [
          {
            icon: 'github',
            mode: 'link',
            content: appConfig.PUBLIC_PROJECT_URL
          }
        ]
      : [],
    footer: {
      message:
        '<p>&copy; 2026 by <a href="https://v.logue.dev">Logue</a>.<br />Licensed under the <a href="https://opensource.org/license/mit">MIT License</a>.</p>'
    }
  }
});
