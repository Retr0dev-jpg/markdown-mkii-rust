<script lang="ts">
  import { erase, guard, move, newNote } from '../lib/actions';
  import { api, type Note } from '../lib/api';
  import { app, type Section } from '../lib/app.svelte';
  import { type Group, groupOf, shortDate } from '../lib/dates';
  import { type Key, language, t } from '../lib/i18n.svelte';
  import type { IconName } from '../lib/icons';
  import { listScreen, row, shift, turn, unfold } from '../lib/motion';
  import BulkMenu from './BulkMenu.svelte';
  import Icon from './Icon.svelte';
  import NewMenu from './NewMenu.svelte';

  /** The side bar is not there, so the ways to create a note move here. */
  let { newHere }: { newHere: boolean } = $props();

  const STEP = 60;

  const tel = $derived(app.kind === 'tel');
  const NAMES: Partial<Record<Section, Key>> = { all: 'allNotes', favorites: 'favorites', archive: 'archive', trash: 'trash' };
  const title = $derived.by(() => {
    const name = NAMES[app.section];
    return name ? t(name) : (app.section.startsWith('tag:') ? '#' : '') + app.section.slice(4);
  });
  const quick = $derived<[Section, string][]>([['all', t('all')], ['favorites', t('favorites')], ...app.categories.map(([c]): [Section, string] => [`cat:${c}`, c])]);

  let list: HTMLElement;
  let limit = $state(STEP);

  /** The notes with the name of each group before its first one: one list, so a row can move across the groups. */
  const rows = $derived.by(() => {
    const now = Date.now();
    const found: { key: string; group: Group; note?: Note }[] = [];
    for (const note of app.visible.slice(0, limit)) {
      const group = groupOf(note.updated, now);
      if (found.at(-1)?.group !== group) found.push({ key: `:${group}`, group });
      found.push({ key: note.id, group, note });
    }
    return found;
  });

  // Another list starts from the top.
  $effect(() => {
    void [app.section, app.query];
    limit = STEP;
    list?.scrollTo(0, 0);
  });

  /** The rows below are added when the end comes near. */
  function more(end: HTMLElement): { destroy: () => void } {
    const seen = new IntersectionObserver(([e]) => e?.isIntersecting && (limit += STEP), { root: list, rootMargin: '600px' });
    seen.observe(end);
    return { destroy: () => seen.disconnect() };
  }

  // The archive searches inside the texts too.
  let wait: ReturnType<typeof setTimeout>;
  $effect(() => {
    const query = app.query.trim();
    void app.notes;
    clearTimeout(wait);
    if (!query) {
      app.hits = null;
      return;
    }
    wait = setTimeout(
      () =>
        guard(async () => {
          const found = await api.search(query);
          if (app.query.trim() === query) app.hits = new Map(found.map((h) => [h.id, h.snippet]));
        }),
      90,
    );
  });

  const chosen = $derived(app.notes.filter((n) => app.selected.has(n.id)));

  /** Where a range chosen with Shift starts. */
  let anchor: string | null = null;

  const selectAll = () => (app.selected = new Set(app.visible.map((n) => n.id)));

  /** With Ctrl a click adds a note to the selection, with Shift all the notes from the last one to this. */
  function click(e: MouseEvent, note: Note): void {
    const keys = !app.mobile && (e.ctrlKey || e.metaKey || e.shiftKey);
    if (!app.selecting && !keys) return void app.open(note.id);
    const ids = app.visible.map((n) => n.id);
    const next = new Set(app.selected);
    if (!app.selecting) {
      app.select(true);
      anchor = app.id && ids.includes(app.id) ? app.id : null;
      if (anchor) next.add(anchor);
    }
    const from = e.shiftKey && anchor ? ids.indexOf(anchor) : -1;
    if (from >= 0) {
      const to = ids.indexOf(note.id);
      for (const id of ids.slice(Math.min(from, to), Math.max(from, to) + 1)) next.add(id);
    } else {
      if (!next.delete(note.id)) next.add(note.id);
      anchor = note.id;
    }
    app.selected = next;
  }

  function contextmenu(e: MouseEvent, note: Note): void {
    e.preventDefault();
    if (app.selecting) return;
    if (tel || app.mobile) {
      // A long press starts a selection, as in the other apps of a phone.
      app.select(true);
      app.selected = new Set([note.id]);
      return;
    }
    app.card = { note, x: e.clientX, y: e.clientY };
    app.menu = 'card';
  }

  function keydown(e: KeyboardEvent): void {
    if (app.selecting && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      return void selectAll();
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    const cards = [...list.querySelectorAll<HTMLElement>('.card')];
    const at = cards.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    cards[at + step]?.focus();
  }

  const excerpt = (n: Note) =>
    app.hits?.get(n.id) || n.excerpt || t(n.protected ? 'hiddenNote' : 'noText');
  const iconOf = (n: Note) => (app.selecting ? 'check' : n.protected ? 'lock' : n.kind) as IconName;
</script>

<section class="list" aria-label={t('noteList')} transition:listScreen|global>
  <div class="lh">
    <h2 class="el">{title}</h2>
    <span class="kb">{app.visible.length}</span>
    <span class="sp"></span>
    {#if app.section === 'trash' && app.visible.length && !app.selecting}
      <button class="ib" aria-label={t('emptyTrash')} title={t('emptyTrash')} onclick={() => erase(app.notes.filter((n) => n.state === 'trash'))}><Icon name="trash" /></button>
    {/if}
    <button class="ib" class:on={app.filtering} aria-label={t('filterList')} aria-expanded={app.filtering} title={t('filterList')} onclick={() => ((app.filtering = !app.filtering), (app.query = ''))}><Icon name="filter" /></button>
    <button class="ib" class:on={app.selecting} aria-label={t('selectMany')} aria-pressed={app.selecting} title={t('selectMany')} onclick={() => app.select(!app.selecting)}><Icon name="checks" /></button>
    {#if newHere}
      <span class="an">
        <button class="ib" class:on={app.menu === 'new'} aria-label={t('moreWays')} aria-haspopup="menu" aria-expanded={app.menu === 'new'} title={t('moreWays')} onclick={() => (app.menu = app.menu === 'new' ? null : 'new')}><Icon name="more" /></button>
        {#if app.menu === 'new'}<NewMenu side="r" />{/if}
      </span>
    {/if}
  </div>
  {#if app.filtering}
    <!-- svelte-ignore a11y_autofocus -->
    <label class="sf2" transition:unfold><Icon name="search" small /><input type="text" autofocus aria-label={t('filterHint')} placeholder={t('filterHint')} bind:value={app.query} /></label>
  {/if}
  {#if tel}
    <div class="lh2">
      {#each quick as [id, name] (id)}<button class="chip" class:on={app.section === id} aria-pressed={app.section === id} onclick={() => app.go(id)}>{name}</button>{/each}
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ls" bind:this={list} onkeydown={keydown}>
    {#each rows as r (r.key)}
      <div class="rw" animate:shift transition:row>
        {#if r.note}
          {@const n = r.note}
          {@const picked = app.selected.has(n.id)}
          <button class="card" class:on={app.selecting ? picked : !tel && n.id === app.id} aria-pressed={app.selecting ? picked : undefined} aria-current={!app.selecting && n.id === app.id ? 'true' : undefined} onclick={(e) => click(e, n)} oncontextmenu={(e) => contextmenu(e, n)}>
            <span class="tile {app.selecting ? (picked ? 'sel' : 'uns') : n.color ? `c-${n.color}` : ''}"><Icon name={iconOf(n)} /></span>
            <span class="cb">
              <span class="row"><span class="ct el sp">{app.titleOf(n)}</span><span class="kb">{shortDate(n.updated, language.current, t('yesterday'))}</span></span>
              <span class="row"><span class="cx el sp">{excerpt(n)}</span>{#if n.favorite}<span class="st2"><Icon name="star" small filled /></span>{/if}</span>
            </span>
          </button>
        {:else}
          <div class="gl">{t(r.group)}</div>
        {/if}
      </div>
    {:else}
      <div class="empty">{t(app.query.trim() ? 'noMatch' : app.section === 'all' ? 'firstNote' : 'noNotes')}</div>
    {/each}
    {#if app.visible.length > limit}{#key limit}<div use:more></div>{/key}{/if}
  </div>
  {#if app.selecting}
    <div class="bulk" in:turn>
      <span class="sp el">{chosen.length === 1 ? t('selectedOne') : t('selectedMany', { n: chosen.length })}</span>
      {#if app.section === 'trash'}
        <button class="ib" aria-label={t('selectAll')} title={t('selectAll')} onclick={selectAll}><Icon name="checks" /></button>
        <button class="ib" aria-label={t('restore')} title={t('restore')} onclick={() => move(chosen, 'trash')}><Icon name="refresh" /></button>
        <button class="ib" aria-label={t('deleteForever')} title={t('deleteForever')} onclick={() => erase(chosen)}><Icon name="trash" /></button>
      {:else}
        <!-- On a phone this is in the menu: the bar has no room for it. -->
        {#if !tel}
          <button class="ib" aria-label={t(app.section === 'archive' ? 'unarchive' : 'archiveNotes')} title={t(app.section === 'archive' ? 'unarchive' : 'archiveNotes')} onclick={() => move(chosen, 'archived')}><Icon name="archive" /></button>
        {/if}
        <button class="ib" aria-label={t('toTrash')} title={t('toTrash')} onclick={() => move(chosen, 'trash')}><Icon name="trash" /></button>
        <button class="ib" class:on={app.menu === 'bulk'} aria-label={t('bulkActions')} aria-haspopup="menu" aria-expanded={app.menu === 'bulk'} title={t('bulkActions')} onclick={() => (app.menu = app.menu === 'bulk' ? null : 'bulk')}><Icon name="more" /></button>
        <!-- As wide as the bar, or it would leave the list on the left. -->
        {#if app.menu === 'bulk'}<BulkMenu notes={chosen} />{/if}
      {/if}
      <button class="btn pri" onclick={() => app.select(false)}>{t('done')}</button>
    </div>
  {:else if tel}
    <button class="fab" onclick={newNote}><Icon name="plus" /><span>{t('newNote')}</span></button>
  {/if}
</section>
