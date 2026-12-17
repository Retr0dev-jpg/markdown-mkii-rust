<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';

  import { toggleLock, windowControls } from '../lib/actions';
  import { app } from '../lib/app.svelte';
  import { search, shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { shown } from '../lib/keys';
  import Icon from './Icon.svelte';

  /** Below the width of a PC only the name and the buttons of the window stay. */
  let { slim }: { slim: boolean } = $props();

  let full = $state(false);

  function side(): void {
    if (app.focus) {
      app.focus = false;
      app.sideHidden = false;
    } else {
      app.sideHidden = !app.sideHidden;
    }
  }

  onMount(() => {
    if (app.mobile) return;
    const win = getCurrentWindow();
    const read = async () => (full = await win.isMaximized());
    void read();
    const off = win.onResized(read);
    return () => void off.then((stop) => stop());
  });
</script>

<header class="top" class:slim data-tauri-drag-region="deep">
  <div class="tl">
    {#if !slim}<button class="ib" aria-label={t('toggleSidebar')} title={t('toggleSidebar')} onclick={side}><Icon name="menu" /></button>{/if}
    <svg class="mk" viewBox="0 0 26 26" aria-hidden="true"><rect width="26" height="26" rx="7" /><path d="M6 17.5V9l3.8 4.4L13.6 9v8.5M19 8.5v8M16.4 14.2l2.6 2.8 2.6-2.8" /></svg>
    <span>Markdown MkII</span>
  </div>
  {#if !slim}
    <button class="find" onclick={search}><Icon name="search" small /><span class="sp el">{t('findAnything')}</span><span class="kb">{shown(shortcut('search'), language.current === 'it')}</span></button>
  {/if}
  <span class="sp"></span>
  {#if !slim}
    <button class="btn gh" onclick={toggleLock}><Icon name={app.vault.unlocked ? 'unlock' : 'lock'} /><span>{t(app.vault.unlocked ? 'lockNotes' : 'unlockNotes')}</span></button>
    <button class="ib" class:on={app.settingsOpen} aria-label={t('settings')} title={t('settings')} onclick={() => (app.settingsOpen = !app.settingsOpen)}><Icon name="sliders" /></button>
  {/if}
  {#if !app.mobile}
    <div class="wb">
      <button aria-label={t('minimize')} onclick={windowControls.minimize}><Icon name="minus" /></button>
      <button aria-label={t('maximize')} onclick={windowControls.maximize}><Icon name={full ? 'restore' : 'square'} /></button>
      <button class="x" aria-label={t('close')} onclick={windowControls.close}><Icon name="close" /></button>
    </div>
  {/if}
</header>
