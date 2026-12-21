<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { AppFrame, AppMark, back, Button, combination, Cover, dialogs, EN, IconButton, IT, LEVEL, menus, type Place, Root, setTexts, shown, SideBar, systemBars, toasts, viewport } from 'mkii-ui';
  import { appWindow, followBackButton } from 'mkii-ui/tauri';
  import { onMount, untrack } from 'svelte';

  import { dropped, leaveApp, newNote, openTitle, toggleLock } from './lib/actions';
  import { printer } from './lib/android';
  import { api } from './lib/api';
  import { app, type Section } from './lib/app.svelte';
  import appIcons from './lib/appicons.json';
  import { press, search, shortcut } from './lib/commands.svelte';
  import { language, t } from './lib/i18n.svelte';
  import { nav } from './lib/motion';
  import Drawn from './parts/Drawn.svelte';
  import Library from './parts/Library.svelte';
  import NewMenu from './parts/NewMenu.svelte';
  import NoteList from './parts/NoteList.svelte';
  import NoteMenu from './parts/NoteMenu.svelte';
  import NoteView from './parts/NoteView.svelte';
  import Search from './parts/Search.svelte';
  import SettingsView from './parts/SettingsView.svelte';
  import Slides from './parts/Slides.svelte';

  const pc = $derived(viewport.kind === 'pc');
  const phone = $derived(viewport.kind === 'phone');
  const keys = (id: string) => shown(shortcut(id), language.current === 'it');

  /** On a phone held on its side the keyboard leaves room for the text and nothing else. */
  const cramped = $derived(viewport.mobile && viewport.height <= 300 && app.typing);
  const sideOff = $derived(app.sideHidden || app.focus);
  const showList = $derived(pc ? !app.focus : phone || (app.screen !== 'library' && !app.focus));

  // A PC has the sections of the library in its side bar. Smaller screens have four places, and the library is one.
  const places = $derived<Place[]>([
    ...app.sections.map((s): Place => ({ id: s.id, label: t(s.name), icon: s.icon, count: s.count || '', sizes: ['pc'] })),
    { id: 'notes', label: t('notes'), icon: 'notes', sizes: ['tablet', 'phone'] },
    { id: 'search', label: t('search'), icon: 'search', sizes: ['tablet', 'phone'] },
    { id: 'library', label: t('library'), icon: 'books', sizes: ['tablet', 'phone'] },
    { id: 'settings', label: t('settings'), icon: 'sliders', news: phone && !!app.update, sizes: ['tablet', 'phone'] },
  ]);

  const current = $derived.by(() => {
    if (pc) return app.settingsOpen ? '' : app.section;
    return app.place === 'list' || app.place === 'note' ? 'notes' : app.place;
  });

  function go(id: string): void {
    if (pc) return app.go(id as Section);
    if (id === 'search') return search();
    app.searching = false;
    menus.close();
    if (id === 'settings') {
      app.pageOpen = false;
      app.settingsOpen = true;
    } else {
      app.settingsOpen = false;
      app.screen = id === 'library' ? 'library' : 'list';
    }
  }

  /** The button of the top bar brings the side bar back when only the text was wanted. */
  function hideSide(hidden: boolean): void {
    if (app.focus) {
      app.focus = false;
      app.sideHidden = false;
    } else {
      app.sideHidden = hidden;
    }
  }

  const SIZES = { 13: [12.5, 22], 14: [13.5, 24], 15: [15, 26], 17: [17, 29] } as Record<number, [number, number]>;
  const size = $derived(SIZES[app.settings.fontSize] ?? [13.5, 24]);

  // What the editor looks like follows the settings.
  $effect(() => {
    const { lineNumbers, currentLine, wrap, closeBrackets, spellcheck, typewriter, minimap } = app.settings;
    const wanted = {
      lineNumbers: lineNumbers && !phone,
      currentLine,
      wrap,
      closeBrackets,
      spellcheck,
      typewriter,
      minimap: minimap && pc && app.shown === 'write',
      readOnly: !app.editable,
      touch: viewport.mobile,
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

  // The few words the pieces of the library say by themselves, in the words of the app. Those of the pieces
  // the app does not use stay as the library has them.
  $effect.pre(() => {
    setTexts({
      ...(language.current === 'it' ? IT : EN),
      cancel: t('cancel'),
      close: t('close'),
      closeMenu: t('closeMenu'),
      closeSearch: t('closeSearch'),
      back: t('back'),
      copy: t('copy'),
      copied: t('copied'),
      showPassword: t('showPassword'),
      hidePassword: t('hidePassword'),
      navigation: t('navigation'),
      toggleSide: t('toggleSidebar'),
      minimize: t('minimize'),
      maximize: t('maximize'),
      restore: t('restoreWindow'),
      results: t('results'),
      noResults: t('noResults'),
    });
  });

  $effect(() => systemBars.secret(!!app.note?.protected && app.status === 'ready' && (!phone || app.screen === 'note')));

  // What Esc and the back button of Android close, beside what the pieces of the library add by themselves.
  function closes(level: number, open: () => boolean, close: () => void): void {
    $effect(() => {
      if (open()) return back.add(level, close);
    });
  }
  closes(LEVEL.full, () => !!app.slides, () => (app.slides = null));
  closes(LEVEL.section, () => app.settingsOpen, () => (app.settingsOpen = false));
  closes(LEVEL.selection, () => app.selecting, () => app.select(false));
  // The note of a phone is a `Cover`, which adds itself.
  closes(LEVEL.screen, () => phone && app.screen === 'library', () => app.toList());

  // Android handles its back button by itself when there is nothing of ours to close.
  followBackButton();

  function keydown(e: KeyboardEvent): void {
    touch();
    if (e.defaultPrevented || e.isComposing) return;
    const keys = combination(e);
    if (keys === 'Escape' && !app.listening) {
      // Here and not in `Root`, which hears the key after the text editor.
      if (back.go()) e.preventDefault();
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
    const unfollow = viewport.mobile ? undefined : appWindow.follow();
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
    if (!viewport.mobile) {
      listeners.push(
        getCurrentWindow().onCloseRequested(async (event) => {
          if (!(await leaveApp())) event.preventDefault();
        }),
      );
    }
    requestAnimationFrame(() => void api.windowReady());
    return () => {
      unfollow?.();
      document.removeEventListener('visibilitychange', hidden);
      for (const l of listeners) void l.then((off) => off());
    };
  });

  // For the links of the preview.
  app.openTitle = openTitle;
</script>

<svelte:window onkeydowncapture={keydown} onpointerdown={touch} onwheel={touch} oncontextmenu={contextmenu} />

{#snippet library()}
  <SideBar label={t('library')} title={t('library')}><Library /></SideBar>
{/snippet}

<!-- `dark` is for the stylesheet of a drawn note, which exported pages share. -->
<Root theme={app.settings.theme} accent={app.settings.accent} density={app.settings.density} animations={app.settings.animations} class={app.dark ? 'dark' : ''} style="--ed:{size[0]}px;--lh:{size[1]}px">
  <AppFrame
    name="Markdown MkII"
    {places}
    {current}
    onnavigate={go}
    search={{ label: t('findAnything'), keys: keys('search'), onclick: search }}
    action={{ label: t('newNote'), title: `${t('newNote')}  ${keys('new')}`, onclick: newNote, menu: { name: 'new', label: t('moreWays') } }}
    bind:sideHidden={() => sideOff, hideSide}
    bare={cramped}
    window={viewport.mobile ? null : appWindow}
    sideLabel={t('library')}
  >
    {#snippet mark(size)}<AppMark path={appIcons.signs.hand} {size} />{/snippet}
    {#snippet top()}
      <Button variant="bare" icon={app.vault.unlocked ? 'unlock' : 'lock'} onclick={toggleLock}>{t(app.vault.unlocked ? 'lockNotes' : 'unlockNotes')}</Button>
      <IconButton icon="sliders" label={t('settings')} on={app.settingsOpen} news={!!app.update} data-news={app.update ? '' : undefined} onclick={() => (app.settingsOpen = !app.settingsOpen)} />
    {/snippet}
    {#snippet actionMenu()}<NewMenu />{/snippet}
    {#snippet side()}<Library />{/snippet}
    {#snippet beside()}
      {#if viewport.kind === 'tablet' && app.screen === 'library' && !app.settingsOpen && !cramped}{@render library()}{/if}
    {/snippet}

    {#if phone && app.searching}
      <Search />
    {:else if app.settingsOpen}
      <SettingsView />
    {:else}
      {#if phone && app.screen === 'library'}
        {@render library()}
      {:else if showList && !cramped}
        <NoteList newHere={!pc || sideOff} />
      {/if}
      {#if !phone}<NoteView bare={cramped} />{/if}
    {/if}
  </AppFrame>

  {#if phone && app.place === 'note'}
    <Cover label={t('note')} onback={() => app.toList()}><NoteView /></Cover>
  {/if}
  {#if !phone && app.searching}<Search />{/if}
  {#if app.card}<NoteMenu name="card" note={app.card.note} at={app.card} />{/if}
  {#if app.slides}<Slides pages={app.slides} />{/if}
</Root>

{#if app.print}<div id="print" class={['mkii', { bare: printer.available }]} data-theme="light" data-accent={app.settings.accent}><Drawn html={app.print} /></div>{/if}
