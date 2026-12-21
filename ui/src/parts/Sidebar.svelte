<script lang="ts">
  import { newNote, toggleLock } from '../lib/actions';
  import { app, type Section } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { type Key, language, t } from '../lib/i18n.svelte';
  import type { IconName } from '../lib/icons';
  import { shown } from '../lib/keys';
  import { sideScreen } from '../lib/motion';
  import Icon from './Icon.svelte';
  import NewMenu from './NewMenu.svelte';

  const pc = $derived(app.kind === 'pc');

  const sections = $derived<[Section, Key, IconName, number][]>([
    ['all', 'allNotes', 'notes', app.live.length],
    ['favorites', 'favorites', 'star', app.live.filter((n) => n.favorite).length],
    ['archive', 'archive', 'archive', app.notes.filter((n) => n.state === 'archived').length],
    ['trash', 'trash', 'trash', app.notes.filter((n) => n.state === 'trash').length],
  ]);
</script>

{#snippet item(section: Section, name: string, icon: IconName, n: number)}
  {@const on = app.section === section && !app.settingsOpen}
  <button class="si" class:on aria-current={on ? 'true' : undefined} onclick={() => app.go(section)}><Icon name={icon} /><span class="sp el">{name}</span><span class="kb">{n || ''}</span></button>
{/snippet}

<nav class="side" aria-label={t('library')} transition:sideScreen>
  {#if pc}
    <div class="nw">
      <button class="n1" title="{t('newNote')}  {shown(shortcut('new'), language.current === 'it')}" onclick={newNote}><Icon name="plus" /><span>{t('newNote')}</span></button>
      <button class="n2" aria-label={t('moreWays')} aria-haspopup="menu" aria-expanded={app.menu === 'new'} title={t('moreWays')} onclick={() => (app.menu = app.menu === 'new' ? null : 'new')}><Icon name="down" small /></button>
      {#if app.menu === 'new'}<NewMenu side="l" />{/if}
    </div>
  {:else}
    <h2 class="hd">{t('library')}</h2>
  {/if}
  <div class="ss">
    {#each sections as [id, name, icon, n] (id)}{@render item(id, t(name), icon, n)}{/each}
    {#if app.categories.length}
      <div class="sl">{t('categories')}</div>
      {#each app.categories as [name, n] (name)}{@render item(`cat:${name}`, name, 'folder', n)}{/each}
    {/if}
    {#if app.tags.length}
      <div class="sl">{t('tags')}</div>
      <div class="chips">
        {#each app.tags as [name] (name)}
          {@const on = app.section === `tag:${name}`}
          <button class="chip" class:on aria-pressed={on} onclick={() => app.go(on ? 'all' : `tag:${name}`)}>#{name}</button>
        {/each}
      </div>
    {/if}
    {#if !pc}
      <div class="sl">{t('protectedNotes')}</div>
      <button class="si" onclick={toggleLock}><Icon name={app.vault.unlocked ? 'unlock' : 'lock'} /><span class="sp">{t(app.vault.unlocked ? 'lockNotes' : 'unlockNotes')}</span></button>
    {/if}
  </div>
</nav>
