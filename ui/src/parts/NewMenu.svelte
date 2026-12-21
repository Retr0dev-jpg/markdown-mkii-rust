<script lang="ts">
  import { dailyNote, importFiles, importFolder, importOld, meetingNote, newNote } from '../lib/actions';
  import { app } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { shown } from '../lib/keys';
  import { pop } from '../lib/motion';
  import Icon from './Icon.svelte';
  import { popup } from './popup';

  let { side }: { side: 'l' | 'r' } = $props();

  const key = (id: string) => (app.mobile ? '' : shown(shortcut(id), language.current === 'it'));
</script>

<div class="pop {side}" role="menu" use:popup transition:pop>
  <button class="mi" role="menuitem" onclick={newNote}><Icon name="plus" /><span class="sp">{t('newNote')}</span><span class="kb">{key('new')}</span></button>
  <button class="mi" role="menuitem" onclick={dailyNote}><Icon name="cal" /><span class="sp">{t('dailyNote')}</span></button>
  <button class="mi" role="menuitem" onclick={meetingNote}><Icon name="quote" /><span class="sp">{t('fromTemplate')}</span></button>
  <div class="ms"></div>
  <button class="mi" role="menuitem" onclick={importFiles}><Icon name="notes" /><span class="sp">{t('importFiles')}</span><span class="kb">{key('import')}</span></button>
  {#if app.platform !== 'ios'}<button class="mi" role="menuitem" onclick={importFolder}><Icon name="folder" /><span class="sp">{t('importFolder')}</span></button>{/if}
  <button class="mi" role="menuitem" onclick={importOld}><Icon name="clock" /><span class="sp">{t('importOld')}</span></button>
</div>
