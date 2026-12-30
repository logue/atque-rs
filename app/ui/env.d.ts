/// <reference types="rstack/types" />

/** Application display name (from PUBLIC_APP_NAME). */
declare const __APP_NAME__: string;

/** Application version (from VERSION). */
declare const __APP_VERSION__: string;

/** Build date in ISO 8601 format. */
declare const __BUILD_DATE__: string;

/** Variables exposed from the root app.env and .env files. */
interface ImportMetaEnv {
  /** Application display name. */
  readonly PUBLIC_APP_NAME?: string;
  /** Project repository URL used in the UI. */
  readonly PUBLIC_PROJECT_URL?: string;
}

declare module '*.yaml' {
  import type { LocaleMessageDictionary, VueMessageType } from 'vue-i18n';

  const messages: LocaleMessageDictionary<VueMessageType>;
  export default messages;
}

declare module '@carbon/icons/es/*.js' {
  import type { CarbonIcon } from '@carbon/web-components/es/globals/internal/icon-loader-utils.js';

  const icon: CarbonIcon;
  export default icon;
}

declare module '*.vue' {
  import type { DefineComponent } from 'vue';

  const component: DefineComponent<object, object, unknown>;
  export default component;
}
