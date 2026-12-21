<script lang="ts">
  import { onBackButtonPress } from '@tauri-apps/api/app';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount, untrack } from 'svelte';

  import { dropped, leaveApp, newNote, openTitle } from './lib/actions';
  import { printer, systemBars } from './lib/android';
  import { api } from './lib/api';
  import { app } from './lib/app.svelte';
  import { press, search } from './lib/commands.svelte';
  import { dialogs, toasts } from './lib/dialog.svelte';
  import { t } from './lib/i18n.svelte';
  import type { IconName } from './lib/icons';
  import { combination } from './lib/keys';
  import { covered, nav, shade, toast } from './lib/motion';
  import DialogBox from './parts/DialogBox.svelte';
  import Icon from './parts/Icon.svelte';
  import NoteList from './parts/NoteList.svelte';
  import NoteMenu from './parts/NoteMenu.svelte';
  import NoteView from './parts/NoteView.svelte';
  import Search from './parts/Search.svelte';
  import SettingsView from './parts/SettingsView.svelte';
  import Sidebar from './parts/Sidebar.svelte';
  import Slides from './parts/Slides.svelte';
  import TopBar from './parts/TopBar.svelte';

  const pc = $derived(app.kind === 'pc');
  const tel = $derived(app.kind === 'tel');
  const sideOff = $derived(app.sideHidden || app.focus);

  const place = $derived(app.place);

  const showSide = $derived(pc ? !sideOff : tel ? place === 'library' : app.screen === 'library' && !app.settingsOpen);
  const showList = $derived(!app.settingsOpen && (pc ? !app.focus : tel ? place === 'list' : app.screen !== 'library' && !app.focus));
  const showNote = $derived(!app.settingsOpen && (!tel || place === 'note'));

  const places: { name: 'notes' | 'search' | 'library' | 'settings'; icon: IconName; at: string; go: () => void }[] = [
    { name: 'notes', icon: 'notes', at: 'list', go: () => visit('list') },
    { name: 'search', icon: 'search', at: 'search', go: search },
    { name: 'library', icon: 'books', at: 'library', go: () => visit('library') },
    {
      name: 'settings',
      icon: 'sliders',
      at: 'settings',
      go: () => {
        app.searching = false;
        app.menu = null;
        app.pageOpen = false;
        app.settingsOpen = true;
      },
    },
  ];

  function visit(screen: 'list' | 'library'): void {
    app.settingsOpen = false;
    app.searching = false;
    app.menu = null;
    app.screen = screen;
  }

  const SIZES = { 13: [12.5, 22], 14: [13.5, 24], 15: [15, 26], 17: [17, 29] } as Record<number, [number, number]>;
  const size = $derived(SIZES[app.settings.fontSize] ?? [13.5, 24]);

  // What the editor looks like follows the settings.
  $effect(() => {
    const { lineNumbers, currentLine, wrap, closeBrackets, spellcheck, typewriter, minimap } = app.settings;
    const wanted = {
      lineNumbers: lineNumbers && !tel,
      currentLine,
      wrap,
      closeBrackets,
      spellcheck,
      typewriter,
      minimap: minimap && pc && app.shown === 'write',
      readOnly: !app.editable,
      touch: app.mobile,
      label: t('noteText'),
      lang: document.documentElement.lang,
    };
    untrack(() => app.editor.configure(wanted));
  });

  // What comes on the screen moves according to what was there.
  $effect.pre(() => {
    const now = { from: app.place, view: app.shown };
    void app.focus;
    return () => void Object.assign(nav, now);
  });

  // The preview is drawn again when it appears and when its colours or its language change.
  $effect(() => {
    void [app.look, app.showPreview];
    untrack(() => void app.draw(true));
  });

  $effect(() => systemBars.dark(app.dark));
  $effect(() => systemBars.secret(!!app.note?.protected && app.status === 'ready' && (!tel || app.screen === 'note')));

  // Android handles its back button by itself when there is nothing of ours to close.
  $effect(() => {
    if (!app.mobile || !app.canBack) return;
    const listener = onBackButtonPress(() => void app.back());
    return () => void listener.then((l) => l.unregister());
  });

  function keydown(e: KeyboardEvent): void {
    touch();
    if (e.defaultPrevented || e.isComposing) return;
    const keys = combination(e);
    if (keys === 'Escape' && !app.listening) {
      if (app.back()) e.preventDefault();
      else if (app.focus) app.focus = false;
      return;
    }
    if (dialogs.current || app.slides || app.listening) return;
    const target = e.target as HTMLElement;
    const elsewhere = !target.closest('.cm-content') && target.matches('input, textarea, [contenteditable]');
    if (press(keys, !elsewhere)) {
      e.preventDefault();
      e.stopPropagation();
    } else if (['Ctrl+R', 'Ctrl+Shift+R', 'Ctrl+P', 'Ctrl+U', 'Ctrl+G', 'Ctrl+J', 'F3', 'F5', 'F7'].includes(keys) && !target.closest('.cm-editor')) {
      // Keys of a browser that make no sense in an app.
      e.preventDefault();
    } else if (keys === 'Ctrl+F' && !target.closest('.cm-editor')) {
      e.preventDefault();
      press('Ctrl+H', true);
    }
  }

  let last = 0;

  /** Tells Rust that someone is here, so the protected notes stay open. */
  function touch(): void {
    if (!app.vault.unlocked || Date.now() - last < 15_000) return;
    last = Date.now();
    void api.touch();
  }

  function contextmenu(e: MouseEvent): void {
    const target = e.target as HTMLElement;
    const text = getSelection()?.toString();
    if (!target.closest('input, textarea, .cm-content') && !(text && target.closest('.doc'))) e.preventDefault();
  }

  onMount(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)');
    const scheme = () => (app.systemDark = dark.matches);
    scheme();
    dark.addEventListener('change', scheme);
    const hidden = () => {
      if (document.visibilityState === 'hidden') void app.saver.flush();
      else if (app.vault.unlocked) void api.touch();
    };
    document.addEventListener('visibilitychange', hidden);
    addEventListener('blur', hidden);
    const listeners = [
      listen('vault-locked', async () => {
        await app.vaultChanged(await api.vaultLock());
        toasts.say(t('lockedNow'));
      }),
      listen<{ notes: number; others: number }>('files-dropped', ({ payload }) => void dropped(payload.notes, payload.others)),
    ];
    if (!app.mobile) {
      listeners.push(
        getCurrentWindow().onCloseRequested(async (event) => {
          if (!(await leaveApp())) event.preventDefault();
        }),
      );
    }
    requestAnimationFrame(() => void api.windowReady());
    return () => {
      dark.removeEventListener('change', scheme);
      document.removeEventListener('visibilitychange', hidden);
      for (const l of listeners) void l.then((off) => off());
    };
  });

  // For the links of the preview.
  app.openTitle = openTitle;
</script>

<svelte:window bind:innerWidth={app.width} onkeydowncapture={keydown} onpointerdown={touch} onwheel={touch} oncontextmenu={contextmenu} />

<div
  class="app d-{app.kind} a-{app.settings.accent} den-{app.settings.density}"
  class:dark={app.dark}
  class:mid={app.narrow}
  class:ns={pc && sideOff}
  class:mob={app.mobile}
  class:full={!!app.slides}
  class:still={!app.settings.animations}
  style:--ed="{size[0]}px"
  style:--lh="{size[1]}px"
>
  {#if app.menu}<button class="scrim" aria-label={t('closeMenu')} transition:shade onclick={() => (app.menu = null)}></button>{/if}

  {#if pc || !app.mobile}<TopBar slim={!pc} />{/if}

  <div class="bod">
    {#if app.kind === 'tab'}
      <nav class="rail" aria-label={t('navigation')}>
        <button class="fab" aria-label={t('newNote')} title={t('newNote')} onclick={newNote}><Icon name="plus" /></button>
        {#each places as p (p.name)}
          <button class="nv" class:on={(place === 'note' ? 'list' : place) === p.at} onclick={p.go}><Icon name={p.icon} /><span>{t(p.name)}</span></button>
        {/each}
      </nav>
    {/if}

    {#if showSide}<Sidebar />{/if}

    {#if !tel || place === 'list' || place === 'note' || place === 'settings'}
      <div class="sheet">
        {#if showList}<NoteList newHere={!pc || sideOff} />{/if}
        {#if showNote}<NoteView />{/if}
        {#if app.settingsOpen}<SettingsView />{/if}
      </div>
    {/if}

    {#if app.searching}<Search />{/if}
  </div>

  {#if tel && place !== 'note'}
    <nav class="bar" aria-label={t('navigation')} out:covered>
      {#each places as p (p.name)}
        <button class="nv" class:on={place === p.at} class:news={p.name === 'settings' && !!app.update} onclick={p.go}><Icon name={p.icon} /><span>{t(p.name)}</span></button>
      {/each}
    </nav>
  {/if}

  {#if app.menu === 'card' && app.card}
    <NoteMenu note={app.card.note} at={app.card} />
  {/if}
  {#if app.slides}<Slides pages={app.slides} />{/if}
  {#if dialogs.current}{#key dialogs.current}<DialogBox question={dialogs.current} />{/key}{/if}
  {#if toasts.current}
    {@const { text, action } = toasts.current}
    <div class="toast" role="status" transition:toast>
      <span>{text}</span>
      {#if action}<button onclick={() => toasts.act()}>{action.label}</button>{/if}
    </div>
  {/if}
</div>

{#if app.print}<div id="print" class="app a-{app.settings.accent}" class:bare={printer.available}><article class="doc">{@html app.print}</article></div>{/if}
