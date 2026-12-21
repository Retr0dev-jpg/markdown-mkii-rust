<script lang="ts">
  import { Menu, MenuItem, MenuSeparator, menus, Swatch, viewport } from 'mkii-ui';

  import { addLabel, changeMany, exportMarkdown, move, protect } from '../lib/actions';
  import type { Note } from '../lib/api';
  import { app, COLOURS } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';

  /** What can be done to the selected notes together. */
  let { notes }: { notes: Note[] } = $props();

  let view = $state<'all' | 'category' | 'tags'>('all');

  const every = (has: (n: Note) => boolean) => notes.length > 0 && notes.every(has);
  const favorite = $derived(every((n) => n.favorite));
  const guarded = $derived(every((n) => n.protected));
  const color = $derived(every((n) => n.color === notes[0]?.color) ? notes[0]?.color : undefined);
  const archived = $derived(app.section === 'archive');

  /** Checked when every note has it, a dash when only some do. */
  const mark = (has: (n: Note) => boolean) => (every(has) ? true : notes.some(has) ? 'mixed' : false);

  function toggleTag(tag: string): void {
    void changeMany(notes, every((n) => n.tags.includes(tag)) ? { removeTags: [tag] } : { addTags: [tag] });
  }

  // Each time it opens, it starts from its first page.
  $effect(() => {
    if (menus.open === 'bulk') view = 'all';
  });
</script>

<!-- As wide as what it is written in, or it would leave the list on the left. -->
<Menu name="bulk" up fill label={t('bulkActions')}>
  {#if view === 'all'}
    <MenuItem icon="checks" onclick={() => (app.selected = new Set(app.visible.map((n) => n.id)))}>{t('selectAll')}</MenuItem>
    {#if viewport.kind === 'phone'}<MenuItem icon="archive" onclick={() => move(notes, 'archived')}>{t(archived ? 'unarchive' : 'archiveNotes')}</MenuItem>{/if}
    <MenuSeparator />
    <MenuItem icon="star" onclick={() => changeMany(notes, { favorite: !favorite })}>{t(favorite ? 'unfavorite' : 'addFavorite')}</MenuItem>
    <MenuItem icon="folder" more onclick={() => (view = 'category')}>{t('category')}</MenuItem>
    <MenuItem icon="tag" more onclick={() => (view = 'tags')}>{t('tags')}</MenuItem>
    <div class="colours" role="group" aria-label={t('color')}>
      {#each COLOURS as c (c)}
        <Swatch fluid color={c || null} label={c ? t(c) : t('noColor')} picked={color === c} onclick={() => (menus.close(), changeMany(notes, { color: c }))} />
      {/each}
    </div>
    <MenuSeparator />
    <MenuItem icon={guarded ? 'unlock' : 'lock'} onclick={() => protect(notes)}>{t(guarded ? 'unprotect' : 'protectNotes')}</MenuItem>
    <MenuItem icon="notes" onclick={() => exportMarkdown(notes)}>{t('exportMarkdown')}</MenuItem>
  {:else}
    <MenuItem icon="back" keep onclick={() => (view = 'all')}>{t(view === 'category' ? 'category' : 'tags')}</MenuItem>
    <MenuSeparator />
    {#if view === 'category'}
      {#each app.categories as [name] (name)}
        <MenuItem checked={mark((n) => n.category === name)} onclick={() => changeMany(notes, { category: name })}>{name}</MenuItem>
      {/each}
      <MenuItem checked={mark((n) => !n.category)} onclick={() => changeMany(notes, { category: '' })}>{t('noCategory')}</MenuItem>
      <MenuSeparator />
      <MenuItem icon="plus" onclick={() => addLabel('category', notes)}>{t('newCategory')}</MenuItem>
    {:else}
      {#each app.tags as [name] (name)}
        <MenuItem checked={mark((n) => n.tags.includes(name))} keep onclick={() => toggleTag(name)}>#{name}</MenuItem>
      {/each}
      {#if app.tags.length}<MenuSeparator />{/if}
      <MenuItem icon="plus" onclick={() => addLabel('tag', notes)}>{t('newTag')}</MenuItem>
    {/if}
  {/if}
</Menu>

<style>
  /* Nine in a row, each no wider than its share. */
  .colours {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    justify-items: center;
    gap: 4px;
    padding: 8px 6px;
  }
</style>
