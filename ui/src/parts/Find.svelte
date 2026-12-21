<script lang="ts">
  import {
    closeSearchPanel,
    findNext,
    findPrevious,
    getSearchQuery,
    replaceAll,
    replaceNext,
    SearchQuery,
    setSearchQuery,
  } from '@codemirror/search';
  import type { EditorView, ViewUpdate } from '@codemirror/view';
  import { Button, Icon, IconButton, viewport } from 'mkii-ui';
  import { untrack } from 'svelte';

  import { t } from '../lib/i18n.svelte';

  let { view }: { view: EditorView } = $props();

  const LIMIT = 999;

  const first = untrack(() => getSearchQuery(view.state));
  const readOnly = untrack(() => view.state.readOnly);
  let find = $state(first.search);
  let replace = $state(first.replace);
  let exact = $state(first.caseSensitive);
  let regexp = $state(first.regexp);
  let count = $state('');
  let input: HTMLInputElement;
  /** On a phone the two buttons are lower than the others, to leave the text some room. */
  const low = $derived(viewport.kind === 'phone' ? 'height:40px' : undefined);

  function send(): void {
    const query = new SearchQuery({ search: find, replace, caseSensitive: exact, regexp, literal: true });
    view.dispatch({ effects: setSearchQuery.of(query) });
    tally();
  }

  function tally(): void {
    const query = getSearchQuery(view.state);
    if (!query.valid) {
      count = find ? '0' : '';
      return;
    }
    const here = view.state.selection.main;
    const cursor = query.getCursor(view.state);
    let [total, at] = [0, 0];
    for (let next = cursor.next(); !next.done && total <= LIMIT; next = cursor.next()) {
      total += 1;
      if (next.value.from === here.from && next.value.to === here.to) at = total;
    }
    count = total > LIMIT ? `${LIMIT}+` : at ? `${at}/${total}` : String(total);
  }

  export function focus(): void {
    input.focus();
    input.select();
    tally();
  }

  export function changed(update: ViewUpdate): void {
    for (const effect of update.transactions.flatMap((tr) => tr.effects)) {
      // Opening the panel again takes the selected text as what to find.
      if (effect.is(setSearchQuery)) find = effect.value.search;
    }
    if (update.docChanged || update.selectionSet) tally();
  }

  function close(): void {
    closeSearchPanel(view);
    view.focus();
  }

  function enter(e: KeyboardEvent, run: () => void): void {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    run();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus, a11y_no_noninteractive_element_interactions -->
<div
  class="fnd"
  role="search"
  data-surface="ground"
  onkeydown={(e) => {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    close();
  }}
>
  <div class="line">
    <label class="ff">
      <Icon name="search" small />
      <input
        bind:this={input}
        bind:value={find}
        type="text"
        aria-label={t('find')}
        placeholder={t('find')}
        oninput={send}
        onkeydown={(e) => enter(e, () => (e.shiftKey ? findPrevious : findNext)(view))}
      />
      <span class="count">{count}</span>
    </label>
    <IconButton icon="up" label={t('findPrevious')} onclick={() => findPrevious(view)} />
    <IconButton icon="down" label={t('findNext')} onclick={() => findNext(view)} />
    <IconButton label={t('matchCase')} on={exact} aria-pressed={exact} onclick={() => ((exact = !exact), send())}><span class="letters">Aa</span></IconButton>
    <IconButton label={t('useRegexp')} on={regexp} aria-pressed={regexp} onclick={() => ((regexp = !regexp), send())}><span class="letters">.*</span></IconButton>
    <IconButton icon="close" label={t('close')} onclick={close} />
  </div>
  {#if !readOnly}
    <div class="line">
      <label class="ff">
        <Icon name="pen" small />
        <input
          bind:value={replace}
          type="text"
          aria-label={t('replaceWith')}
          placeholder={t('replaceWith')}
          oninput={send}
          onkeydown={(e) => enter(e, () => replaceNext(view))}
        />
      </label>
      <span class="acts">
        <Button style={low} onclick={() => replaceNext(view)}>{t('replaceOne')}</Button>
        <Button style={low} onclick={() => replaceAll(view)}>{t('replaceAll')}</Button>
      </span>
    </div>
  {/if}
</div>
