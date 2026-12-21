<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type Hit } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { available, commands, nameOf, shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import type { IconName } from '../lib/icons';
  import { shown } from '../lib/keys';
  import { palette, shade } from '../lib/motion';
  import Icon from './Icon.svelte';

  interface Result {
    key: string;
    name: string;
    side: string;
    icon: IconName;
    rank: number;
    hint?: string;
    run: () => unknown;
  }

  let query = $state('');
  let at = $state(0);
  let inside = $state.raw<Hit[]>([]);
  let input: HTMLInputElement;
  let list: HTMLElement;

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
      const items = found.map((h): Result => ({ key: `h${h.line}`, name: h.text, side: t('headingN', { n: h.level }), icon: 'notes', rank: 0, run: () => ((app.searching = false), app.jump(h.line)) }));
      return items.length ? [{ name: t('headingsHere'), items }] : [];
    }
    const words = new Map(inside.map((h) => [h.id, h.snippet]));
    const recent = app.live.toSorted((a, b) => b.updated - a.updated);
    const notes = best(
      recent.map((n): Result => {
        const r = rank(app.titleOf(n));
        return {
          key: n.id,
          name: app.titleOf(n),
          side: n.category,
          icon: n.protected ? 'lock' : 'notes',
          rank: r < 9 ? r : words.has(n.id) ? 4 : 9,
          hint: r < 9 ? '' : words.get(n.id),
          run: () => app.open(n.id),
        };
      }),
      wanted ? 8 : 4,
    );
    const orders = best(
      commands.filter((c) => c.id !== 'search' && available(c)).map((c): Result => ({
        key: c.id,
        name: nameOf(c),
        side: app.kind === 'pc' && !app.mobile ? shown(shortcut(c.id), language.current === 'it') : '',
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

  const flat = $derived(groups.flatMap((g) => g.items));
  const chosen = $derived(flat[Math.min(at, flat.length - 1)]);

  function keydown(e: KeyboardEvent): void {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) {
      e.preventDefault();
      at = (Math.min(at, flat.length - 1) + step + flat.length) % Math.max(1, flat.length);
      queueMicrotask(() => list.querySelector('.ri.on')?.scrollIntoView({ block: 'nearest' }));
    } else if (e.key === 'Enter' && chosen && !e.isComposing) {
      e.preventDefault();
      void chosen.run();
    }
  }

  onMount(() => {
    const before = document.activeElement as HTMLElement | null;
    input.focus({ preventScroll: true });
    return () => {
      if (document.activeElement === document.body && !app.mobile) before?.focus?.({ preventScroll: true });
    };
  });
</script>

{#if app.kind !== 'tel'}<button class="scrim d" aria-label={t('closeSearch')} in:shade|global onclick={() => (app.searching = false)}></button>{/if}
<div class="spot" role="search" aria-label={t('findAnything')} transition:palette>
  <label>
    <Icon name="search" />
    <input type="text" role="combobox" aria-expanded="true" aria-controls="found" aria-activedescendant={chosen ? `f-${chosen.key}` : undefined} autocomplete="off" aria-label={t('findAnything')} placeholder={t('findAnything')} bind:this={input} bind:value={query} oninput={() => (at = 0)} onkeydown={keydown} />
  </label>
  <div class="sr" id="found" role="listbox" aria-label={t('results')} bind:this={list}>
    {#each groups as g (g.name)}
      <div class="sg" role="presentation">{g.name}</div>
      {#each g.items as r (r.key)}
        <button class="ri" class:on={r === chosen} class:two={r.hint} id="f-{r.key}" role="option" aria-selected={r === chosen} tabindex="-1" onclick={() => r.run()}>
          <Icon name={r.icon} />
          <span class="sp el"><span>{r.name}</span>{#if r.hint}<small class="el">{r.hint}</small>{/if}</span>
          <span class="kb">{r.side}</span>
        </button>
      {/each}
    {:else}
      <div class="empty">{t('noResults')}</div>
    {/each}
  </div>
  <div class="hint"><span>{t('arrowsHint')}</span><span>{t('enterHint')}</span><span>{t('hashHint')}</span></div>
</div>
