<script lang="ts">
  import { canPrint, duplicate, erase, exportHtml, exportMarkdown, move, printNote, protect, share, slides } from '../lib/actions';
  import type { Note } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { shown } from '../lib/keys';
  import { pop } from '../lib/motion';
  import Icon from './Icon.svelte';
  import { popup } from './popup';

  /** `at` is the place of the pointer, when the menu opens from the list. */
  let { note, at }: { note: Note; at?: { x: number; y: number } } = $props();

  const open = $derived(note.id === app.id && app.status === 'ready');
  const locked = $derived(note.protected && !app.vault.unlocked);
  const key = (id: string) => (app.kind === 'pc' && !app.mobile ? shown(shortcut(id), language.current === 'it') : '');

  function history(): void {
    app.menu = null;
    app.tab = 'versions';
    app.panel = true;
  }

  /** Keeps the menu inside the window. */
  function place(menu: HTMLElement): void {
    if (!at) return;
    const { width, height } = menu.getBoundingClientRect();
    menu.style.left = `${Math.min(at.x, innerWidth - width - 8)}px`;
    menu.style.top = `${Math.max(8, Math.min(at.y, innerHeight - height - 8))}px`;
  }
</script>

<div class="pop {at ? 'at' : 'r'}" role="menu" use:place use:popup transition:pop>
  {#if at}
    <button class="mi" role="menuitem" onclick={() => ((app.menu = null), app.patch([note.id], { favorite: !note.favorite }))}><Icon name="star" filled={note.favorite} /><span class="sp">{t('favorite')}</span></button>
  {/if}
  {#if !locked}
    <button class="mi" role="menuitem" onclick={() => duplicate(note)}><Icon name="copy" /><span class="sp">{t('duplicate')}</span></button>
  {/if}
  <button class="mi" role="menuitem" onclick={() => protect([note])}><Icon name={note.protected ? 'unlock' : 'lock'} /><span class="sp">{t(note.protected ? 'unprotect' : 'protect')}</span></button>
  {#if open && !at}
    <button class="mi" role="menuitem" onclick={history}><Icon name="clock" /><span class="sp">{t('history')}</span></button>
    <div class="ms"></div>
    <button class="mi" role="menuitem" onclick={slides}><Icon name="eye" /><span class="sp">{t('slides')}</span><span class="kb">{key('slides')}</span></button>
    {#if app.kind === 'pc'}
      <button class="mi" role="menuitem" onclick={() => ((app.menu = null), (app.focus = !app.focus))}><Icon name="focus" /><span class="sp">{t(app.focus ? 'leaveFocus' : 'focusMode')}</span><span class="kb">{key('focus')}</span></button>
    {/if}
    <div class="ms"></div>
    <button class="mi" role="menuitem" onclick={share}><Icon name={app.mobile ? 'share' : 'copy'} /><span class="sp">{t(app.mobile ? 'share' : 'copyText')}</span></button>
  {/if}
  {#if !locked}
    <button class="mi" role="menuitem" onclick={() => exportMarkdown([note])}><Icon name="notes" /><span class="sp">{t('exportMarkdown')}</span></button>
    <button class="mi" role="menuitem" onclick={() => exportHtml(note)}><Icon name="code" /><span class="sp">{t('exportHtml')}</span></button>
  {/if}
  {#if open && !at && canPrint()}
    <button class="mi" role="menuitem" onclick={printNote}><Icon name="print" /><span class="sp">{t('print')}</span></button>
  {/if}
  <div class="ms"></div>
  {#if note.state !== 'trash'}
    <button class="mi" role="menuitem" onclick={() => move([note], 'archived')}><Icon name="archive" /><span class="sp">{t(note.state === 'archived' ? 'unarchive' : 'archiveNote')}</span></button>
  {/if}
  <button class="mi" role="menuitem" onclick={() => move([note], 'trash')}><Icon name={note.state === 'trash' ? 'refresh' : 'trash'} /><span class="sp">{t(note.state === 'trash' ? 'restore' : 'toTrash')}</span></button>
  {#if note.state === 'trash'}
    <button class="mi bad" role="menuitem" onclick={() => erase([note])}><Icon name="trash" /><span class="sp">{t('deleteForever')}</span></button>
  {/if}
</div>
