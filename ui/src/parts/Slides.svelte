<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount, untrack } from 'svelte';

  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import Icon from './Icon.svelte';

  let props: { pages: string[] } = $props();
  // Closing empties the source before this part goes away.
  const pages = untrack(() => props.pages);

  let at = $state(0);
  let box: HTMLElement;
  let from = 0;

  const go = (to: number) => (at = Math.max(0, Math.min(pages.length - 1, to)));

  function keydown(e: KeyboardEvent): void {
    const to = { ArrowRight: at + 1, ArrowDown: at + 1, PageDown: at + 1, ' ': at + 1, Enter: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, PageUp: at - 1, Backspace: at - 1, Home: 0, End: pages.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    go(to);
  }

  onMount(() => {
    box.focus();
    if (app.mobile) return;
    const win = getCurrentWindow();
    void win.setFullscreen(true);
    return () => void win.setFullscreen(false);
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<section class="show" tabindex="0" aria-label={t('slides')} bind:this={box} onkeydown={keydown} ontouchstart={(e) => (from = e.touches[0]?.clientX ?? 0)} ontouchend={(e) => {
  const moved = (e.changedTouches[0]?.clientX ?? from) - from;
  if (Math.abs(moved) > 60) go(at + (moved < 0 ? 1 : -1));
}}>
  {#key at}<div class="page"><article class="doc">{@html pages[at] ?? ''}</article></div>{/key}
  <div class="turn">
    <button class="ib" aria-label={t('back')} disabled={at === 0} onclick={() => go(at - 1)}><Icon name="left" /></button>
    <span aria-live="polite">{t('slideN', { n: at + 1, total: pages.length })}</span>
    <button class="ib" aria-label={t('nextSlide')} disabled={at === pages.length - 1} onclick={() => go(at + 1)}><Icon name="right" /></button>
    <button class="ib" aria-label={t('close')} title={t('close')} onclick={() => (app.slides = null)}><Icon name="close" /></button>
  </div>
</section>
