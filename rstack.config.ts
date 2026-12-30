import { define } from 'rstack';

/**
 * Workspace root Rstack configuration.
 *
 * Holds the checks run against staged files by `.rstack/hooks/pre-commit`.
 * Build and test settings live in each package's own `rstack.config.ts`.
 *
 * @see {@link https://rstack.rs/guide/git-hooks | Git Hooks}
 */
define.staged({
  '*.{js,ts,vue,mjs,cjs,mts,cts}': ['oxlint -c oxc.config.ts --fix', 'oxfmt -c oxc.config.ts'],
  '*.{json,jsonc,md,mdx,css,scss,html,yml,yaml,toml}': 'oxfmt -c oxc.config.ts'
});
