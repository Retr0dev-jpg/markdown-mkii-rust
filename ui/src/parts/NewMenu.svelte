<script lang="ts">
  import { Menu, MenuItem, MenuSeparator, shown } from 'mkii-ui';

  import { dailyNote, importFiles, importFolder, importOld, meetingNote, newNote } from '../lib/actions';
  import { app } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';

  /** The edge of the button it hangs from that it keeps. */
  let { align = 'start' }: { align?: 'start' | 'end' } = $props();

  const key = (id: string) => shown(shortcut(id), language.current === 'it');
</script>

<Menu name="new" {align} label={t('moreWays')}>
  <MenuItem icon="plus" shortcut={key('new')} onclick={newNote}>{t('newNote')}</MenuItem>
  <MenuItem icon="cal" onclick={dailyNote}>{t('dailyNote')}</MenuItem>
  <MenuItem icon="quote" onclick={meetingNote}>{t('fromTemplate')}</MenuItem>
  <MenuSeparator />
  <MenuItem icon="notes" shortcut={key('import')} onclick={importFiles}>{t('importFiles')}</MenuItem>
  {#if app.platform !== 'ios'}<MenuItem icon="folder" onclick={importFolder}>{t('importFolder')}</MenuItem>{/if}
  <MenuItem icon="clock" onclick={importOld}>{t('importOld')}</MenuItem>
</Menu>
