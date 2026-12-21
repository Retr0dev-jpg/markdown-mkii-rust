/**
 * The movements that only this app has: the list and the panes of a note know what the app showed before. Everything
 * else that comes and goes is moved by the pieces of the library, with `motion` of mkii-ui.
 */
import { motion, viewport } from 'mkii-ui';

import { app, type Place, type View } from './app.svelte';

const { drift, fade, fold } = motion;

const VIEWS: View[] = ['write', 'split', 'read', 'board'];

/** What the app showed before its last change of place, focus or view. Kept by `App.svelte`. */
export const nav = { from: 'list' as Place, view: 'split' as View };

/** The note after the settings. On a phone it is a screen of its own, which `Cover` moves. */
export const noteScreen = motion.motion((out) => (viewport.kind !== 'phone' && !out && nav.from === 'settings' ? fade(140) : null));

/** The list: one of the places of a phone, a column that folds away on a PC when only the text is wanted. */
export const listScreen = motion.motion((out, node) => {
  if (viewport.kind === 'phone') return out ? null : drift(170, 0, 8);
  if (viewport.kind === 'tablet') return out ? null : fade(140);
  if (out) return app.focus && !app.settingsOpen ? fold(node) : null;
  return nav.from === 'settings' ? fade(140) : fold(node);
});

/** A pane of the note after a change of view. The editor only fades: it measures itself where it stands. */
export const pane = motion.motion((out, node) => {
  if (out) return null;
  if (node.classList.contains('src')) return fade(130);
  const side = Math.sign(VIEWS.indexOf(app.shown) - VIEWS.indexOf(nav.view)) || 1;
  return drift(150, side * 12, 0);
});
