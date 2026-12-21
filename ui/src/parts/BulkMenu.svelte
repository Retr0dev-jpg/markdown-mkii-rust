<script lang="ts">
  import { addLabel, changeMany, exportMarkdown, move, protect } from '../lib/actions';
  import type { Note } from '../lib/api';
  import { app, COLOURS } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { IconName } from '../lib/icons';
  import { pop } from '../lib/motion';
  import Icon from './Icon.svelte';
  import { popup } from './popup';

  /** What can be done to the selected notes together. */
  let { notes }: { notes: Note[] } = $props();

  let view = $state<'all' | 'category' | 'tags'>('all');

  const every = (has: (n: Note) => boolean) => notes.length > 0 && notes.every(has);
  const favorite = $derived(every((n) => n.favorite));
  const guarded = $derived(every((n) => n.protected));
  const color = $derived(every((n) => n.color === notes[0]?.color) ? notes[0]?.color : undefined);
  const archived = $derived(app.section === 'archive');

  /** Checked when every note has it, a dash when only some do. */
  const mark = (has: (n: Note) => boolean): IconName | null => (every(has) ? 'check' : notes.some(has) ? 'minus' : null);

  function toggleTag(tag: string): void {
    void changeMany(notes, every((n) => n.tags.includes(tag)) ? { removeTags: [tag] } : { addTags: [tag] });
  }

  function close(run: () => unknown): void {
    app.menu = null;
    void run();
  }
</script>

{#snippet item(icon: IconName | null, name: string, run: () => void, more = false)}
  <button class="mi" role="menuitem" onclick={run}>
    {#if icon}<Icon name={icon} />{:else}<span class="i"></span>{/if}
    <span class="sp el">{name}</span>
    {#if more}<Icon name="right" small />{/if}
  </button>
{/snippet}

<!-- Opened again while it was leaving, it starts from its first page. -->
<div class="pop up" role="menu" use:popup transition:pop onintrostart={() => (view = 'all')}>
  {#if view === 'all'}
    {@render item('checks', t('selectAll'), () => close(() => (app.selected = new Set(app.visible.map((n) => n.id)))))}
    {#if app.kind === 'tel'}{@render item('archive', t(archived ? 'unarchive' : 'archiveNotes'), () => move(notes, 'archived'))}{/if}
    <div class="ms"></div>
    {@render item('star', t(favorite ? 'unfavorite' : 'addFavorite'), () => close(() => changeMany(notes, { favorite: !favorite })))}
    {@render item('folder', t('category'), () => (view = 'category'), true)}
    {@render item('tag', t('tags'), () => (view = 'tags'), true)}
    <div class="chips dots-row" role="group" aria-label={t('color')}>
      {#each COLOURS as c (c)}
        {@const name = c ? t(c) : t('noColor')}
        <button class="dot c-{c || 'no'}" class:pk={color === c} aria-label={name} aria-pressed={color === c} title={name} onclick={() => close(() => changeMany(notes, { color: c }))}></button>
      {/each}
    </div>
    <div class="ms"></div>
    {@render item(guarded ? 'unlock' : 'lock', t(guarded ? 'unprotect' : 'protectNotes'), () => protect(notes))}
    {@render item('notes', t('exportMarkdown'), () => exportMarkdown(notes))}
  {:else}
    {@render item('back', t(view === 'category' ? 'category' : 'tags'), () => (view = 'all'))}
    <div class="ms"></div>
    {#if view === 'category'}
      {#each app.categories as [name] (name)}
        {@render item(mark((n) => n.category === name), name, () => close(() => changeMany(notes, { category: name })))}
      {/each}
      {@render item(mark((n) => !n.category), t('noCategory'), () => close(() => changeMany(notes, { category: '' })))}
      <div class="ms"></div>
      {@render item('plus', t('newCategory'), () => close(() => addLabel('category', notes)))}
    {:else}
      {#each app.tags as [name] (name)}
        {@render item(mark((n) => n.tags.includes(name)), `#${name}`, () => toggleTag(name))}
      {/each}
      {#if app.tags.length}<div class="ms"></div>{/if}
      {@render item('plus', t('newTag'), () => close(() => addLabel('tag', notes)))}
    {/if}
  {/if}
</div>
