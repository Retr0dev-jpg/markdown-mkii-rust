<script lang="ts">
  import { SearchBox, type SearchItem, shown, viewport } from 'mkii-ui';

  import { api, type Hit } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { available, commands, nameOf, shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';

  /** A note, a command or a heading that was found, and what choosing it does. */
  interface Result extends SearchItem {
    rank: number;
    run: () => unknown;
  }

  let query = $state('');
  let inside = $state.raw<Hit[]>([]);

  const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const wanted = $derived(plain(query.trim()));

  /** Names that start with the words come first, then those that contain them. */
  function rank(name: string): number {
    const text = plain(name);
    if (!wanted || text.startsWith(wanted)) return 0;
    if (text.includes(` ${wanted}`)) return 1;
    if (text.includes(wanted)) return 2;
    return wanted.split(/\s+/).every((w) => text.includes(w)) ? 3 : 9;
  }

  // The words inside the notes are found by the archive.
  let wait: ReturnType<typeof setTimeout>;
  $effect(() => {
    const words = query.trim();
    clearTimeout(wait);
    if (words.length < 2 || words.startsWith('#')) {
      inside = [];
      return;
    }
    wait = setTimeout(async () => {
      const found = await api.search(words).catch(() => []);
      if (query.trim() === words) inside = found.slice(0, 30);
    }, 90);
  });

  const best = (found: Result[], most: number) => found.filter((r) => r.rank < 9).sort((a, b) => a.rank - b.rank).slice(0, most);

  const groups = $derived.by(() => {
    if (wanted.startsWith('#')) {
      const words = wanted.slice(1).trim();
      const found = app.outline.headings.filter((h) => plain(h.text).includes(words));
      const items = found.map((h): Result => ({ id: `h${h.line}`, title: h.text, side: t('headingN', { n: h.level }), icon: 'notes', rank: 0, run: () => ((app.searching = false), app.jump(h.line)) }));
      return items.length ? [{ name: t('headingsHere'), items }] : [];
    }
    const words = new Map(inside.map((h) => [h.id, h.snippet]));
    const recent = app.live.toSorted((a, b) => b.updated - a.updated);
    const notes = best(
      recent.map((n): Result => {
        const r = rank(app.titleOf(n));
        return {
          id: n.id,
          title: app.titleOf(n),
          side: n.category,
          icon: n.protected ? 'lock' : 'notes',
          rank: r < 9 ? r : words.has(n.id) ? 4 : 9,
          text: r < 9 ? '' : words.get(n.id),
          run: () => app.open(n.id),
        };
      }),
      wanted ? 8 : 4,
    );
    const orders = best(
      commands.filter((c) => c.id !== 'search' && available(c)).map((c): Result => ({
        id: c.id,
        title: nameOf(c),
        side: viewport.kind === 'pc' && !viewport.mobile ? shown(shortcut(c.id), language.current === 'it') : '',
        icon: c.icon,
        rank: rank(nameOf(c)),
        run: () => ((app.searching = false), c.run()),
      })),
      wanted ? 8 : 6,
    );
    return [
      { name: t('notes'), items: notes },
      { name: t('commands'), items: orders },
    ]
      .filter((g) => g.items.length)
      .sort((a, b) => (a.items[0]?.rank ?? 0) - (b.items[0]?.rank ?? 0));
  });
</script>

<SearchBox
  label={t('findAnything')}
  bind:query
  {groups}
  onpick={(found) => void found.run()}
  onclose={() => (app.searching = false)}
  hints={[t('arrowsHint'), t('enterHint'), t('hashHint')]}
  empty={t('noResults')}
/>
