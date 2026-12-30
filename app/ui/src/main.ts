import '@/styles/main.scss';

import { createApp } from 'vue';

import App from '@/App.vue';
import '@/plugins/carbon';
import { i18n } from '@/plugins/i18n';
import { pinia } from '@/store';

const app = createApp(App);

app.use(i18n);
app.use(pinia);
app.mount('#app');
