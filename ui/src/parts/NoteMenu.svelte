<script lang="ts">
  import { Menu, MenuItem, MenuSeparator, shown, viewport } from 'mkii-ui';

  import { canPrint, duplicate, erase, exportHtml, exportMarkdown, move, printNote, protect, share, slides } from '../lib/actions';
  import type { Note } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';

  /** `name` opens it. `at` is the place of the pointer, when the menu opens from the list. */
  let { name, note, at }: { name: string; note: Note; at?: { x: number; y: number } } = $props();

  const open = $derived(note.id === app.id && app.status === 'ready');
  const locked = $derived(note.protected && !app.vault.unlocked);
  const key = (id: string) => (viewport.kind === 'pc' ? shown(shortcut(id), language.current === 'it') : '');

  function history(): void {
    app.tab = 'versions';
    app.panel = true;
  }
</script>

<Menu {name} align="end" {at} label={t('moreActions')}>
  {#if at}
    <MenuItem icon="star" filled={note.favorite} onclick={() => app.patch([note.id], { favorite: !note.favorite })}>{t('favorite')}</MenuItem>
  {/if}
  {#if !locked}
    <MenuItem icon="copy" onclick={() => duplicate(note)}>{t('duplicate')}</MenuItem>
  {/if}
  <MenuItem icon={note.protected ? 'unlock' : 'lock'} onclick={() => protect([note])}>{t(note.protected ? 'unprotect' : 'protect')}</MenuItem>
  {#if open && !at}
    <MenuItem icon="clock" onclick={history}>{t('history')}</MenuItem>
    <MenuSeparator />
    <MenuItem icon="eye" shortcut={key('slides')} onclick={slides}>{t('slides')}</MenuItem>
    {#if viewport.kind === 'pc'}
      <MenuItem icon="focus" shortcut={key('focus')} onclick={() => (app.focus = !app.focus)}>{t(app.focus ? 'leaveFocus' : 'focusMode')}</MenuItem>
    {/if}
    <MenuSeparator />
    <MenuItem icon={viewport.mobile ? 'share' : 'copy'} onclick={share}>{t(viewport.mobile ? 'share' : 'copyText')}</MenuItem>
  {/if}
  {#if !locked}
    <MenuItem icon="notes" onclick={() => exportMarkdown([note])}>{t('exportMarkdown')}</MenuItem>
    <MenuItem icon="code" onclick={() => exportHtml(note)}>{t('exportHtml')}</MenuItem>
  {/if}
  {#if open && !at && canPrint()}
    <MenuItem icon="print" onclick={printNote}>{t('print')}</MenuItem>
  {/if}
  <MenuSeparator />
  {#if note.state !== 'trash'}
    <MenuItem icon="archive" onclick={() => move([note], 'archived')}>{t(note.state === 'archived' ? 'unarchive' : 'archiveNote')}</MenuItem>
  {/if}
  <MenuItem icon={note.state === 'trash' ? 'refresh' : 'trash'} onclick={() => move([note], 'trash')}>{t(note.state === 'trash' ? 'restore' : 'toTrash')}</MenuItem>
  {#if note.state === 'trash'}
    <MenuItem icon="trash" danger onclick={() => erase([note])}>{t('deleteForever')}</MenuItem>
  {/if}
</Menu>
