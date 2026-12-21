<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { IconButton, portal, viewport } from 'mkii-ui';
  import { onMount, untrack } from 'svelte';

  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import Drawn from './Drawn.svelte';

  let props: { pages: string[] } = $props();
  // Closing empties the source before this part goes away.
  const pages = untrack(() => props.pages);

  let at = $state(0);
  let from = 0;

  const moved = portal();

  /** Above everything, the note of a phone included, and with the keyboard. */
  function stage(box: HTMLElement): (() => void) | void {
    const back = moved(box);
    box.focus();
    return back;
  }

  const go = (to: number) => (at = Math.max(0, Math.min(pages.length - 1, to)));

  function keydown(e: KeyboardEvent): void {
    const to = { ArrowRight: at + 1, ArrowDown: at + 1, PageDown: at + 1, ' ': at + 1, Enter: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, PageUp: at - 1, Backspace: at - 1, Home: 0, End: pages.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    go(to);
  }

  onMount(() => {
    if (viewport.mobile) return;
    const win = getCurrentWindow();
    void win.setFullscreen(true);
    return () => void win.setFullscreen(false);
  });
</script>

<span class="mark">
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<section class="show" data-surface="sheet" tabindex="0" aria-label={t('slides')} {@attach stage} onkeydown={keydown} ontouchstart={(e) => (from = e.touches[0]?.clientX ?? 0)} ontouchend={(e) => {
  const moved = (e.changedTouches[0]?.clientX ?? from) - from;
  if (Math.abs(moved) > 60) go(at + (moved < 0 ? 1 : -1));
}}>
  {#key at}<div class="page"><Drawn html={pages[at] ?? ''} /></div>{/key}
  <div class="turn">
    <IconButton icon="left" label={t('back')} disabled={at === 0} onclick={() => go(at - 1)} />
    <span aria-live="polite">{t('slideN', { n: at + 1, total: pages.length })}</span>
    <IconButton icon="right" label={t('nextSlide')} disabled={at === pages.length - 1} onclick={() => go(at + 1)} />
    <IconButton icon="close" label={t('close')} onclick={() => (app.slides = null)} />
  </div>
</section>
</span>

<style>
  .mark {
    display: contents;
  }
</style>
