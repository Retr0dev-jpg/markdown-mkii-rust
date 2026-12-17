import type { Lang } from './gen/Lang';
import type { Key } from './i18n.svelte';

const locale = (lang: Lang) => (lang === 'it' ? 'it-IT' : 'en-GB');

const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

const daysAgo = (at: number, now: number) => Math.round((day(new Date(now)) - day(new Date(at))) / 86_400_000);

export type Group = Extract<Key, 'today' | 'yesterday' | 'thisMonth' | 'older'>;

export function groupOf(at: number, now = Date.now()): Group {
  const ago = daysAgo(at, now);
  if (ago <= 0) return 'today';
  if (ago === 1) return 'yesterday';
  const [a, b] = [new Date(at), new Date(now)];
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() ? 'thisMonth' : 'older';
}

/** The time for today, the day for this year, the whole date for the others. */
export function shortDate(at: number, lang: Lang, yesterday: string, now = Date.now()): string {
  const date = new Date(at);
  const ago = daysAgo(at, now);
  if (ago <= 0) return date.toLocaleTimeString(locale(lang), { hour: '2-digit', minute: '2-digit' });
  if (ago === 1) return yesterday;
  if (date.getFullYear() === new Date(now).getFullYear()) return date.toLocaleDateString(locale(lang), { day: 'numeric', month: 'short' });
  return date.toLocaleDateString(locale(lang), { day: '2-digit', month: '2-digit', year: '2-digit' });
}

export function fullDate(at: number, lang: Lang): string {
  return new Date(at).toLocaleString(locale(lang), { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}

/** `Giovedì 17 dicembre 2026`: the title of the note of a day. */
export function dayTitle(at: number, lang: Lang): string {
  const text = new Date(at).toLocaleDateString(locale(lang), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function stamp(at: number, lang: Lang): string {
  return new Date(at).toLocaleString(locale(lang), { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' }).replace(',', '');
}

/** `2026-12-17`, for file names. */
export function isoDay(at: number): string {
  const d = new Date(at);
  return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, '0')).join('-');
}
