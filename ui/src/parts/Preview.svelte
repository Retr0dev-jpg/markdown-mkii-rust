<script lang="ts">
  import { onMount } from 'svelte';
  import type { HTMLAttributes } from 'svelte/elements';

  import { copy, guard, tick } from '../lib/actions';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { toasts } from '../lib/dialog.svelte';
  import { t } from '../lib/i18n.svelte';
  import { pane as arrive } from '../lib/motion';
  import { patch } from '../lib/patch';

  let { onmove, ...rest }: { onmove: (line: number) => void } & HTMLAttributes<HTMLDivElement> = $props();

  let pane: HTMLDivElement;
  let doc: HTMLElement;
  /** Source lines and their height in the page, in order. Read again when the page changes. */
  let marks: [number, number][] | null = null;

  function read(): [number, number][] {
    if (marks) return marks;
    const top = pane.getBoundingClientRect().top - pane.scrollTop;
    const found: [number, number][] = [[0, 0]];
    for (const el of doc.querySelectorAll<HTMLElement>('[data-l]')) {
      const line = Number(el.dataset.l);
      const y = el.getBoundingClientRect().top - top - 18;
      const last = found[found.length - 1];
      if (last && line > last[0] && y >= last[1]) found.push([line, y]);
    }
    marks = found;
    return found;
  }

  export function scrollTo(line: number): void {
    if (line === Infinity) {
      pane.scrollTop = pane.scrollHeight;
      return;
    }
    const all = read();
    const i = all.findLastIndex(([l]) => l <= line);
    const [from, y] = all[Math.max(0, i)] ?? [0, 0];
    const next = all[i + 1];
    pane.scrollTop = next ? y + ((line - from) / (next[0] - from)) * (next[1] - y) : y;
  }

  function moved(): void {
    if (pane.scrollTop + pane.clientHeight >= pane.scrollHeight - 2) return onmove(Infinity);
    const all = read();
    const i = Math.max(0, all.findLastIndex(([, y]) => y <= pane.scrollTop));
    const [line, y] = all[i] ?? [0, 0];
    const next = all[i + 1];
    onmove(next ? line + ((pane.scrollTop - y) / Math.max(1, next[1] - y)) * (next[0] - line) : line);
  }

  function heading(slug: string): boolean {
    const found = doc.querySelector(`[data-h="${CSS.escape(slug)}"]`);
    found?.scrollIntoView({ block: 'start' });
    return !!found;
  }

  let drawnFor: string | null = null;

  $effect(() => {
    patch(doc, app.html);
    marks = null;
    if (!app.html) return;
    if (drawnFor !== app.id) {
      drawnFor = app.id;
      pane.scrollTop = 0;
    }
    if (app.target) {
      heading(app.target);
      app.target = null;
    }
  });

  onMount(() => {
    const sizes = new ResizeObserver(() => (marks = null));
    sizes.observe(doc);
    return () => sizes.disconnect();
  });

  async function follow(el: HTMLElement): Promise<void> {
    const { note, to, file, fn, tag } = el.dataset;
    if (note !== undefined) {
      if (await app.openTitle(note)) {
        if (to && app.html) heading(to);
        else app.target = to ?? null;
      }
    } else if (to !== undefined) {
      heading(to);
    } else if (file !== undefined) {
      await guard(async () => {
        if (await api.fileSave(file)) toasts.say(t('attachmentSaved'));
      });
    } else if (fn !== undefined) {
      doc.querySelector(`[data-fd="${CSS.escape(fn)}"]`)?.scrollIntoView({ block: 'center' });
    } else if (tag !== undefined) {
      app.go(`tag:${tag}`);
    } else if (el.dataset.copy !== undefined) {
      await copy(el.parentElement?.querySelector('pre')?.textContent?.replace(/\n$/, '') ?? '');
    } else {
      const href = el.getAttribute('href');
      if (href) await guard(() => api.openUrl(href));
    }
  }

  function click(e: MouseEvent): void {
    const target = e.target as HTMLElement;
    if (target.matches('input[data-t]')) {
      if (!app.editable) e.preventDefault();
      else if (e.button === 0) tick(Number(target.dataset.t));
      return;
    }
    const el = target.closest<HTMLElement>('a, [data-tag], [data-copy]');
    if (!el) return;
    e.preventDefault();
    if (e.button === 0 && !getSelection()?.toString()) void follow(el);
  }

  function key(e: KeyboardEvent): void {
    const el = e.target as HTMLElement;
    if (e.key !== 'Enter' || !el.matches('a:not([href]), [data-tag]')) return;
    e.preventDefault();
    void follow(el);
  }
</script>

<div class="pane" bind:this={pane} onscroll={moved} {...rest} in:arrive>
  <!-- The links inside are reached by the keyboard one by one. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
  <article class="doc" bind:this={doc} onclick={click} onauxclick={click} onkeydowncapture={key}></article>
  {#if app.broken}<div class="empty">{t('previewFailed')}</div>{/if}
</div>
