// Fonts, tokens and base rules of the library first: the rules of the app come after them.
import 'mkii-ui/styles';
import '../../crates/core/assets/doc.css';
import './styles/app.css';

import { dialogs, systemBars } from 'mkii-ui';
import { mount } from 'svelte';

import App from './App.svelte';
import { start } from './lib/actions';
import { api } from './lib/api';
import { problem } from './lib/i18n.svelte';

const root = document.getElementById('root');

try {
  // Nothing is drawn before the settings are known, so the colours never change under the eyes.
  systemBars.follow();
  // What goes wrong inside a question is said in the words of the app.
  dialogs.explain = problem;
  await start();
  // The app is simply there when it opens: its parts move only afterwards.
  if (root) mount(App, { target: root, intro: false });
} catch (error) {
  if (root) root.textContent = problem(error);
  await api.windowReady();
}
