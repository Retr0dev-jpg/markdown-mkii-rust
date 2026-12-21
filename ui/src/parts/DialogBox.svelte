<script lang="ts">
  import { onMount, untrack } from 'svelte';

  import { copy } from '../lib/actions';
  import { dialogs, type Question } from '../lib/dialog.svelte';
  import { problem, t } from '../lib/i18n.svelte';
  import { dialog, dialogShade, hurry } from '../lib/motion';
  import Icon from './Icon.svelte';

  let props: { question: Question } = $props();
  // Closing empties the source before this part goes away.
  const question = untrack(() => props.question);

  let values = $state<Record<string, string>>(Object.fromEntries((question.fields ?? []).map((f) => [f.key, f.value ?? ''])));
  let wrong = $state('');
  let busy = $state(false);
  let box: HTMLElement;

  const ready = $derived((question.fields ?? []).every((f) => f.optional || values[f.key]?.trim()));

  let more = $state('');

  async function showMore(): Promise<void> {
    more = (await question.more?.read().catch(() => '')) ?? '';
  }

  async function submit(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (busy || !ready) return;
    busy = true;
    wrong = '';
    try {
      await question.act?.($state.snapshot(values));
      // The work may have closed this question already, for example by locking the notes.
      if (dialogs.current === question) dialogs.close(true);
    } catch (error) {
      wrong = problem(error);
      busy = false;
    }
  }

  function other(): void {
    question.other?.run();
    dialogs.close(true);
  }

  /** The keyboard stays inside the question. */
  function keydown(e: KeyboardEvent): void {
    if (e.key !== 'Tab') return;
    const all = [...box.querySelectorAll<HTMLElement>('input, textarea, button, a[href]')].filter((el) => !el.matches(':disabled'));
    const [first, last] = [all[0], all.at(-1)];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last?.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first?.focus();
    }
  }

  onMount(() => {
    const before = document.activeElement as HTMLElement | null;
    const field = box.querySelector<HTMLInputElement>('input, textarea');
    (field ?? box.querySelector<HTMLElement>(question.danger ? '.no' : '.yes'))?.focus();
    if (field && 'select' in field) field.select();
    dialogs.closed = () => before?.isConnected && before.focus({ preventScroll: true });
    // A question that is still leaving must not stand beside this one.
    for (const old of document.querySelectorAll<HTMLElement>('.veil')) if (old !== box.parentElement) hurry(old);
  });
</script>

<div class="veil" transition:dialogShade|global>
  <div class="dlg" class:wide={question.html !== undefined} class:brief={question.brief} role="dialog" tabindex="-1" aria-modal="true" aria-labelledby="dlg-title" bind:this={box} onkeydown={keydown} transition:dialog|global>
  <form onsubmit={submit}>
    <h2 id="dlg-title">{question.title}</h2>
    {#if question.text}<p>{question.text}</p>{/if}
    {#if question.code}
      <div class="rc"><code>{question.code}</code><button type="button" class="ib" aria-label={t('copy')} title={t('copy')} onclick={() => copy(question.code ?? '')}><Icon name="copy" /></button></div>
    {/if}
    {#if question.html !== undefined}<div class="past"><article class="doc">{@html question.html}</article></div>{/if}
    {#each question.fields ?? [] as f (f.key)}
      <label class="fl">
        <span>{f.label}</span>
        {#if f.kind === 'area'}
          <textarea rows="8" spellcheck="false" bind:value={values[f.key]} disabled={busy}></textarea>
        {:else}
          <input type={f.kind === 'password' ? 'password' : 'text'} autocomplete="off" spellcheck="false" autocapitalize="off" maxlength={f.max} bind:value={values[f.key]} disabled={busy} />
        {/if}
      </label>
    {/each}
    {#if more}
      <p class="more">{more}</p>
    {:else if question.more}
      <button type="button" class="plain more" onclick={showMore}>{question.more.label}</button>
    {/if}
    {#if busy && question.status}<p class="mut" role="status">{question.status()}</p>{/if}
    {#if wrong}<div class="warn" role="alert">{wrong}</div>{/if}
    <div class="acts">
      {#if question.cancel !== null}<button type="button" class="btn no" disabled={busy} onclick={() => dialogs.close(false)}>{question.cancel ?? t('cancel')}</button>{/if}
      {#if question.other}<button type="button" class="btn" disabled={busy} onclick={other}>{question.other.label}</button>{/if}
      <button class="btn pri yes" class:del={question.danger} disabled={busy || !ready}>{question.confirm}</button>
    </div>
  </form>
  </div>
</div>
