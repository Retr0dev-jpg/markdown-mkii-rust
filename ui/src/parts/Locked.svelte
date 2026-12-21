<script lang="ts">
  import { openVault, recover, unlock, unlockWithDevice } from '../lib/actions';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { problem, t } from '../lib/i18n.svelte';
  import { turn } from '../lib/motion';
  import Icon from './Icon.svelte';

  let password = $state('');
  let wrong = $state('');
  let busy = $state(false);
  let hint = $state('');

  async function showHint(): Promise<void> {
    hint = (await api.vaultHint().catch(() => null)) ?? '';
  }

  const device = $derived(app.vault.device && app.device);

  async function submit(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (!password || busy) return;
    busy = true;
    wrong = '';
    try {
      await unlock(password);
    } catch (error) {
      wrong = problem(error);
    }
    password = '';
    busy = false;
  }
</script>

<form class="lock" onsubmit={submit} in:turn>
  <span class="big"><Icon name="lock" /></span>
  <h2>{t('lockedTitle')}</h2>
  <p>{t('lockedText')}</p>
  {#if !app.vault.configured}
    <button type="button" class="btn pri" onclick={openVault}>{t('choosePassword')}</button>
  {:else}
    {#if device}
      <button type="button" class="btn pri" onclick={() => unlockWithDevice()}><Icon name={app.mobile ? 'finger' : 'face'} /><span>{t(app.mobile ? 'unlockFinger' : 'unlockHello')}</span></button>
    {/if}
    <input type="password" autocomplete="off" aria-label={t('password')} placeholder={t(device ? 'passwordOr' : 'password')} bind:value={password} disabled={busy} />
    {#if wrong}<span class="warn" role="alert">{wrong}</span>{/if}
    {#if !device || password}<button class="btn" class:pri={!device} disabled={!password || busy}>{t('unlock')}</button>{/if}
    {#if hint}
      <p class="more">{hint}</p>
    {:else if app.vault.hint}
      <button type="button" class="plain" onclick={showHint}>{t('showHint')}</button>
    {/if}
    <button type="button" class="plain" onclick={recover}>{t('forgot')}</button>
  {/if}
</form>
