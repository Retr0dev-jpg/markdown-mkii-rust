<script lang="ts">
  import { Anchor, Button, Chip, Chips, Column, Content, EmptyState, Fab, GroupName, Header, Icon, IconButton, type IconName, type LabelColour, ListRow, menus, motion, TextField, viewport } from 'mkii-ui';
  import { erase, guard, move, newNote } from '../lib/actions';
  import { api, type Note } from '../lib/api';
  import { app, type Section } from '../lib/app.svelte';
  import { type Group, groupOf, shortDate } from '../lib/dates';
  import { type Key, language, t } from '../lib/i18n.svelte';
  import { listScreen } from '../lib/motion';
  import BulkMenu from './BulkMenu.svelte';
  import NewMenu from './NewMenu.svelte';

  /** The side bar is not there, so the ways to create a note move here. */
  let { newHere }: { newHere: boolean } = $props();

  const STEP = 60;
  const { row, shift, turn, unfold } = motion;

  const tel = $derived(viewport.kind === 'phone');
  const NAMES: Partial<Record<Section, Key>> = { all: 'allNotes', favorites: 'favorites', archive: 'archive', trash: 'trash' };
  const title = $derived.by(() => {
    const name = NAMES[app.section];
    return name ? t(name) : (app.section.startsWith('tag:') ? '#' : '') + app.section.slice(4);
  });
  const quick = $derived<[Section, string][]>([['all', t('all')], ['favorites', t('favorites')], ...app.categories.map(([c]): [Section, string] => [`cat:${c}`, c])]);

  let list = $state<HTMLElement>();
  let filter = $state<HTMLInputElement>();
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
  function more(end: HTMLElement): () => void {
    const seen = new IntersectionObserver(([e]) => e?.isIntersecting && (limit += STEP), { root: list, rootMargin: '600px' });
    seen.observe(end);
    return () => seen.disconnect();
  }

  // The field of the filter takes the keyboard as soon as it is there.
  $effect(() => filter?.focus());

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
    const keys = !viewport.mobile && (e.ctrlKey || e.metaKey || e.shiftKey);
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
    if (tel || viewport.mobile) {
      // A long press starts a selection, as in the other apps of a phone.
      app.select(true);
      app.selected = new Set([note.id]);
      return;
    }
    app.card = { note, x: e.clientX, y: e.clientY };
    menus.open = 'card';
  }

  function keydown(e: KeyboardEvent): void {
    if (app.selecting && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      return void selectAll();
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    const cards = [...(list?.querySelectorAll<HTMLElement>('[data-note-id] button') ?? [])];
    const at = cards.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    cards[at + step]?.focus();
  }

  const excerpt = (n: Note) =>
    app.hits?.get(n.id) || n.excerpt || t(n.protected ? 'hiddenNote' : 'noText');
  const iconOf = (n: Note) => (n.protected ? 'lock' : n.kind) as IconName;

  // The arrows move along the rows, and Ctrl+A takes them all while choosing.
  $effect(() => {
    list?.addEventListener('keydown', keydown);
    return () => list?.removeEventListener('keydown', keydown);
  });
</script>

<div class="slot" transition:listScreen|global>
  <Column list label={t('noteList')}>
    <Header {title} count={app.visible.length}>
      {#if app.section === 'trash' && app.visible.length && !app.selecting}
        <IconButton icon="trash" label={t('emptyTrash')} onclick={() => erase(app.notes.filter((n) => n.state === 'trash'))} />
      {/if}
      <IconButton icon="filter" label={t('filterList')} on={app.filtering} aria-expanded={app.filtering} onclick={() => ((app.filtering = !app.filtering), (app.query = ''))} />
      <IconButton icon="checks" label={t('selectMany')} on={app.selecting} aria-pressed={app.selecting} onclick={() => app.select(!app.selecting)} />
      {#if newHere}
        <Anchor><IconButton icon="more" label={t('moreWays')} menu="new" /><NewMenu align="end" /></Anchor>
      {/if}
    </Header>
    {#if app.filtering}
      <div class="filter" transition:unfold><TextField size="s" icon="search" aria-label={t('filterHint')} placeholder={t('filterHint')} bind:value={app.query} bind:input={filter} /></div>
    {/if}
    {#if tel}
      <div class="quick">
        <Chips scroll>
          {#each quick as [id, name] (id)}<Chip on={app.section === id} onclick={() => app.go(id)}>{name}</Chip>{/each}
        </Chips>
      </div>
    {/if}
    <Content list room bind:element={list}>
      {#each rows as r, i (r.key)}
        <!-- The attributes say which note the row is: the tests look for them. -->
        <div data-note-id={r.note?.id} data-title={r.note ? app.titleOf(r.note) : undefined} data-color={r.note?.color || undefined} animate:shift transition:row>
          {#if r.note}
            <ListRow
              title={app.titleOf(r.note)}
              text={excerpt(r.note)}
              meta={shortDate(r.note.updated, language.current, t('yesterday'))}
              icon={iconOf(r.note)}
              color={(r.note.color || null) as LabelColour | null}
              selected={!tel && r.note.id === app.id}
              picked={app.selecting ? app.selected.has(r.note.id) : undefined}
              onclick={(e) => r.note && click(e, r.note)}
              oncontextmenu={(e) => r.note && contextmenu(e, r.note)}
            >
              {#snippet mark()}
                {#if r.note?.favorite}<span class="star" data-star><Icon name="star" small filled /></span>{/if}
              {/snippet}
            </ListRow>
          {:else}
            <GroupName first={i === 0}>{t(r.group)}</GroupName>
          {/if}
        </div>
      {:else}
        <EmptyState text={t(app.query.trim() ? 'noMatch' : app.section === 'all' ? 'firstNote' : 'noNotes')} />
      {/each}
      {#if app.visible.length > limit}{#key limit}<div {@attach more}></div>{/key}{/if}
    </Content>
    {#if app.selecting}
      <div class="bulk" data-surface="wash" in:turn>
        <span class="count">{chosen.length === 1 ? t('selectedOne') : t('selectedMany', { n: chosen.length })}</span>
        {#if app.section === 'trash'}
          <IconButton icon="checks" label={t('selectAll')} onclick={selectAll} />
          <IconButton icon="refresh" label={t('restore')} onclick={() => move(chosen, 'trash')} />
          <IconButton icon="trash" label={t('deleteForever')} onclick={() => erase(chosen)} />
        {:else}
          <!-- On a phone this is in the menu: the bar has no room for it. -->
          {#if !tel}
            <IconButton icon="archive" label={t(app.section === 'archive' ? 'unarchive' : 'archiveNotes')} onclick={() => move(chosen, 'archived')} />
          {/if}
          <IconButton icon="trash" label={t('toTrash')} onclick={() => move(chosen, 'trash')} />
          <IconButton icon="more" label={t('bulkActions')} menu="bulk" />
          <!-- The menu hangs from the whole band, eight pixels from its sides. -->
          <div class="hang"><BulkMenu notes={chosen} /></div>
        {/if}
        <Button variant="main" onclick={() => app.select(false)}>{t('done')}</Button>
      </div>
    {:else if tel}
      <Fab label={t('newNote')} extended floating onclick={newNote} />
    {/if}
  </Column>
</div>

<style>
  /* The room of the column: on a PC it folds away sideways with what is in it. */
  .slot {
    display: flex;
    flex: none;
    min-height: 0;
  }

  :global([data-kind='phone']) .slot {
    flex: 1;
    min-width: 0;
  }

  .filter {
    flex: none;
    margin: 0 14px 10px;
  }

  :global([data-kind='phone']) .filter {
    margin: 0 16px 12px;
  }

  .quick {
    flex: none;
    padding: 2px 20px 14px;
  }

  .star {
    display: flex;
    color: var(--acc);
  }

  /* The band under the list while several notes are chosen. */
  .bulk {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 10px 8px 18px;
    background: var(--wash);
    font-weight: 600;
  }

  :global([data-kind='phone']) .bulk {
    padding: 10px 12px 10px 20px;
  }

  .count {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hang {
    position: absolute;
    left: 8px;
    right: 8px;
    top: 0;
    height: 0;
  }
</style>
