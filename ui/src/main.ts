import '@fontsource-variable/figtree';
import '@fontsource-variable/jetbrains-mono';
import '../../crates/core/assets/doc.css';
import './styles/app.css';

import { mount } from 'svelte';

import App from './App.svelte';
import { start } from './lib/actions';
import { systemBars } from './lib/android';
import { api } from './lib/api';
import { problem } from './lib/i18n.svelte';

const root = document.getElementById('root');

try {
  // Nothing is drawn before the settings are known, so the colours never change under the eyes.
  systemBars.follow();
  await start();
  // The app is simply there when it opens: its parts move only afterwards.
  if (root) mount(App, { target: root, intro: false });
} catch (error) {
  if (root) root.textContent = problem(error);
  await api.windowReady();
}
