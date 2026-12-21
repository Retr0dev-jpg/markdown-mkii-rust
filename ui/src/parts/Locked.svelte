<script lang="ts">
  import { Button, LockScreen, PasswordField, viewport } from 'mkii-ui';

  import { openVault, recover, unlock, unlockWithDevice } from '../lib/actions';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { problem, t } from '../lib/i18n.svelte';

  let password = $state('');
  let wrong = $state('');
  let busy = $state(false);
  let hint = $state('');

  async function showHint(): Promise<void> {
    hint = (await api.vaultHint().catch(() => null)) ?? '';
  }

  const device = $derived(app.vault.device && app.device);

  async function submit(): Promise<void> {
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

<LockScreen title={t('lockedTitle')} text={t('lockedText')} onsubmit={submit}>
  {#if !app.vault.configured}
    <Button variant="main" size="xl" wide onclick={openVault}>{t('choosePassword')}</Button>
  {:else}
    {#if device}
      <Button variant="main" size="xl" wide icon={viewport.mobile ? 'finger' : 'face'} onclick={() => unlockWithDevice()}>{t(viewport.mobile ? 'unlockFinger' : 'unlockHello')}</Button>
    {/if}
    <PasswordField size="l" aria-label={t('password')} placeholder={t(device ? 'passwordOr' : 'password')} bind:value={password} disabled={busy} />
    {#if wrong}<span class="wrong" role="alert">{wrong}</span>{/if}
    {#if !device || password}<Button variant={device ? 'quiet' : 'main'} size="xl" wide type="submit" disabled={!password || busy}>{t('unlock')}</Button>{/if}
    {#if hint}
      <p class="hint">{hint}</p>
    {:else if app.vault.hint}
      <Button variant="link" onclick={showHint}>{t('showHint')}</Button>
    {/if}
    <Button variant="link" onclick={recover}>{t('forgot')}</Button>
  {/if}
</LockScreen>

<style>
  .wrong {
    color: var(--bad);
    font-weight: 600;
  }

  .hint {
    max-width: 320px;
    color: var(--ink2);
    font-size: 14.5px;
    text-wrap: pretty;
    overflow-wrap: anywhere;
  }
</style>
