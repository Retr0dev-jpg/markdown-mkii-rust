<script lang="ts">
  import * as act from '../lib/actions';
  import { launcherIcon } from '../lib/android';
  import { api, type Settings } from '../lib/api';
  import { app, type Page } from '../lib/app.svelte';
  import appIcons from '../lib/appicons.json';
  import { commands, shortcut } from '../lib/commands.svelte';
  import { toasts } from '../lib/dialog.svelte';
  import { type Key, language, t } from '../lib/i18n.svelte';
  import type { IconName } from '../lib/icons';
  import { acceptable, combination, shown } from '../lib/keys';
  import { covered, settingsPage, settingsScreen, turn } from '../lib/motion';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';

  const tel = $derived(app.kind === 'tel');
  const desktop = $derived(!app.mobile);

  const PAGES: [Page, Key, IconName][] = [
    ['look', 'setAppearance', 'sun'],
    ['editor', 'setEditor', 'pen'],
    ['writing', 'setWriting', 'compose'],
    ['preview', 'setPreview', 'eye'],
    ['export', 'setExport', 'share'],
    ['keys', 'setShortcuts', 'keys'],
    ['labels', 'setLabels', 'tag'],
    ['security', 'setSecurity', 'lock'],
    ['data', 'setData', 'data'],
    ['about', 'setInfo', 'info'],
  ];
  const pages = $derived(PAGES.filter(([id]) => id !== 'keys' || desktop));
  const title = $derived(PAGES.find(([id]) => id === app.page)?.[1] ?? 'settings');

  const ACCENTS = ['petrolio', 'blu', 'prugna', 'corallo', 'grafite'] as const;

  type Toggle = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

  function listen(e: KeyboardEvent, id: string): void {
    if (app.listening !== id) return;
    const keys = combination(e);
    e.preventDefault();
    e.stopPropagation();
    if (!keys) return;
    if (keys === 'Escape' || keys === 'Tab') {
      app.listening = null;
      return;
    }
    if (keys === 'Backspace' || keys === 'Delete') return void change(id, '');
    if (!acceptable(keys)) return;
    const other = commands.find((c) => c.id !== id && shortcut(c.id) === keys);
    if (other) return toasts.say(t('shortcutTaken', { name: t(other.name) }));
    change(id, keys);
  }

  function change(id: string, keys: string): void {
    app.listening = null;
    void app.set({ shortcuts: { ...app.settings.shortcuts, [id]: keys } });
  }

  $effect(() => () => (app.listening = null));

  let appIcon = $state(launcherIcon.current());

  function chooseIcon(id: string): void {
    launcherIcon.choose(id);
    appIcon = id;
  }

  /** Without a choice the channel is the one of the installed version. */
  const channel = $derived(app.settings.updateChannel === 'auto' ? (app.version.includes('-') ? 'beta' : 'stable') : app.settings.updateChannel);
  const updateHint = $derived(
    app.update ? t('updateFound', { v: app.update.version }) : app.updates === 'checking' ? t('updateChecking') : app.updates === 'none' ? t('upToDate') : t('updateHint'),
  );

  let oldHere = $state(false);
  $effect(() => {
    if (app.page === 'data') void api.oldFind().then((found) => (oldHere = found));
  });
</script>

{#snippet text(name: string, hint = '')}
  <span class="sp">{name}{#if hint}<small>{hint}</small>{/if}</span>
{/snippet}

{#snippet toggle(key: Toggle, name: string, hint = '')}
  <div class="sw-r">
    {@render text(name, hint)}
    <button class="sw" class:on={app.settings[key]} role="switch" aria-checked={app.settings[key]} aria-label={name} onclick={() => app.set({ [key]: !app.settings[key] })}></button>
  </div>
{/snippet}

{#snippet choice(key: keyof Settings, name: string, hint: string, options: [string | number | boolean, string][])}
  <div class="sw-r">
    {@render text(name, hint)}
    <div class="opt" role="group" aria-label={name}>
      {#each options as [value, label] (value)}
        <button class:on={app.settings[key] === value} aria-pressed={app.settings[key] === value} onclick={() => app.set({ [key]: value })}>{label}</button>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet button(name: string, hint: string, label: string, run: () => unknown, danger = false)}
  <div class="sw-r">
    {@render text(name, hint)}
    <button class="btn" class:bad={danger} onclick={run}>{label}</button>
  </div>
{/snippet}

<section class="set" aria-label={t('settings')} in:settingsScreen|global>
  {#if !tel || !app.pageOpen}
    <div class="sn" out:covered>
      {#if tel}
        <h2 class="hd">{t('settings')}</h2>
      {:else}
        <div class="sh"><button class="ib" aria-label={t('backToNotes')} onclick={() => (app.settingsOpen = false)}><Icon name="back" /></button><h2>{t('settings')}</h2></div>
      {/if}
      {#each pages as [id, name, icon] (id)}
        <button class="si" class:on={id === app.page} class:news={id === 'about' && !!app.update} aria-current={id === app.page ? 'page' : undefined} onclick={() => ((app.page = id), (app.pageOpen = true))}><Icon name={icon} /><span>{t(name)}</span></button>
      {/each}
    </div>
  {/if}
  {#if !tel || app.pageOpen}
    <div class="sb" transition:settingsPage>
      {#key app.page}
        <div class="sbi" in:turn>
          <div class="sh">
            {#if tel}<button class="ib" aria-label={t('backToSettings')} onclick={() => (app.pageOpen = false)}><Icon name="back" /></button>{/if}
            <h2>{t(title)}</h2>
          </div>

          {#if app.page === 'look'}
            <h3 class="gt">{t('colors')}</h3>
            {@render choice('theme', t('theme'), t('themeHint'), [['auto', t('device')], ['light', t('light')], ['dark', t('dark')]])}
            <div class="sw-r">
              {@render text(t('accent'), t('accentHint'))}
              <div class="row accents" role="group" aria-label={t('accent')}>
                {#each ACCENTS as a (a)}
                  <button class="ac a-{a}" class:on={app.settings.accent === a} aria-pressed={app.settings.accent === a} aria-label={t(a)} title={t(a)} onclick={() => app.set({ accent: a })}></button>
                {/each}
              </div>
            </div>
            {#if launcherIcon.available}
              <h3 class="gt">{t('appIcon')}</h3>
              <p class="mut none">{t('appIconHint')}</p>
              <div class="aics" role="group" aria-label={t('appIcon')}>
                {#each appIcons.icons as icon (icon.id)}
                  {@const name = t(`icon_${icon.id}` as Key)}
                  <button class:on={appIcon === icon.id} aria-pressed={appIcon === icon.id} aria-label={name} title={name} onclick={() => chooseIcon(icon.id)}><AppIcon {icon} /></button>
                {/each}
              </div>
            {/if}
            <h3 class="gt">{t('lists')}</h3>
            {@render choice('density', t('density'), t('densityHint'), [['comoda', t('roomy')], ['compatta', t('compact')]])}
            <h3 class="gt">{t('motion')}</h3>
            {@render toggle('animations', t('animations'), t('animationsHint'))}
            {#if desktop}
              <h3 class="gt">{t('window')}</h3>
              {@render toggle('rememberWindow', t('rememberWindow'), t('rememberWindowHint'))}
            {/if}
            <h3 class="gt">{t('language')}</h3>
            {@render choice('lang', t('language'), '', [['auto', t('device')], ['it', 'Italiano'], ['en', 'English']])}
          {:else if app.page === 'editor'}
            <h3 class="gt">{t('text')}</h3>
            {@render choice('fontSize', t('fontSize'), '', [[13, t('small')], [14, t('medium')], [15, t('large')], [17, t('huge')]])}
            {#if !tel}{@render toggle('lineNumbers', t('lineNumbers'), t('lineNumbersHint'))}{/if}
            {@render toggle('currentLine', t('currentLine'), t('currentLineHint'))}
            {@render toggle('wrap', t('wrap'), t('wrapHint'))}
            {#if !tel}
              <h3 class="gt">{t('panels')}</h3>
              {@render choice('stacked', t('viewSplit'), t('splitHint'), [[false, t('sideBySide')], [true, t('stacked')]])}
            {/if}
            {#if app.kind === 'pc'}{@render toggle('minimap', t('minimap'), t('minimapHint'))}{/if}
          {:else if app.page === 'writing'}
            <h3 class="gt">{t('whileWriting')}</h3>
            {@render toggle('spellcheck', t('spellcheck'), t('spellcheckHint'))}
            {@render toggle('closeBrackets', t('brackets'))}
            {@render toggle('typewriter', t('typewriter'), t('typewriterHint'))}
            <h3 class="gt">{t('newNotes')}</h3>
            {@render choice('template', t('template'), t('templateHint'), [['blank', t('blank')], ['starter', t('starter')], ['zettel', t('zettel')]])}
          {:else if app.page === 'preview'}
            <h3 class="gt">{t('setPreview')}</h3>
            {@render toggle('live', t('live'), t('liveHint'))}
            {#if !tel}{@render toggle('syncScroll', t('syncScroll'), t('syncScrollHint'))}{/if}
            {@render toggle('remoteImages', t('remote'), t('remoteHint'))}
          {:else if app.page === 'export'}
            <h3 class="gt">HTML</h3>
            {@render choice('htmlDark', t('htmlTheme'), '', [[false, t('light')], [true, t('dark')]])}
            {@render toggle('htmlToc', t('htmlToc'), t('htmlTocHint'))}
            <h3 class="gt">{t('notes')}</h3>
            {@render button(t('exportAll'), t('exportAllHint'), t('export'), () => act.exportMarkdown(app.notes.filter((n) => n.state !== 'trash')))}
          {:else if app.page === 'keys'}
            <h3 class="gt">{t('clickShortcut')}</h3>
            {#each commands as c (c.id)}
              {@const keys = shortcut(c.id)}
              <div class="sw-r slim">
                {@render text(t(c.name))}
                <button class="btn" class:pri={app.listening === c.id} onclick={() => (app.listening = app.listening === c.id ? null : c.id)} onkeydowncapture={(e) => listen(e, c.id)} onblur={() => (app.listening = null)}>
                  {app.listening === c.id ? t('pressKeys') : keys ? shown(keys, language.current === 'it') : t('noShortcut')}
                </button>
              </div>
            {/each}
            {@render button(t('resetShortcuts'), '', t('resetButton'), () => app.set({ shortcuts: {} }))}
          {:else if app.page === 'labels'}
            {#each [{ kind: 'category' as const, name: t('categories'), list: app.categories, none: t('noCategories') }, { kind: 'tag' as const, name: t('tags'), list: app.tags, none: t('noTags') }] as group (group.kind)}
              <h3 class="gt">{group.name}</h3>
              {#each group.list as [name, n] (name)}
                <div class="sw-r">
                  {@render text(group.kind === 'tag' ? `#${name}` : name, t('noteCount', { n }))}
                  <button class="btn" onclick={() => act.renameLabel(group.kind, name)}>{t('rename')}</button>
                  <button class="ib" aria-label="{t('remove')} {name}" title={t('remove')} onclick={() => act.removeLabel(group.kind, name)}><Icon name="trash" /></button>
                </div>
              {:else}
                <p class="mut none">{group.none}</p>
              {/each}
            {/each}
          {:else if app.page === 'security'}
            <h3 class="gt">{t('unlocking')}</h3>
            {@render button(t('password'), t('passwordHint'), t(app.vault.configured ? 'changePassword' : 'choosePassword'), act.changePassword)}
            {#if app.device}
              <div class="sw-r">
                {@render text(t(desktop ? 'hello' : 'finger'), t(desktop ? 'helloHint' : 'fingerHint'))}
                <button class="sw" class:on={app.vault.device} role="switch" aria-checked={app.vault.device} aria-label={t(desktop ? 'hello' : 'finger')} onclick={() => act.setDevice(!app.vault.device)}></button>
              </div>
            {/if}
            {#if app.vault.configured}
              {@render button(t('hintRow'), t('hintRowHint'), t(app.vault.hint ? 'hintChange' : 'hintSet'), act.setHint)}
              {@render button(t('recoverCode'), t('codeHint'), t('newCode'), act.newCode)}
            {/if}
            <h3 class="gt">{t('locking')}</h3>
            {@render choice('idleMinutes', t('autoLock'), t('autoLockHint'), [[1, '1'], [5, '5'], [15, '15'], [30, '30']])}
            <div class="sw-r">
              {@render text(t('hideDetails'), t('hideDetailsHint'))}
              <button class="sw" class:on={app.vault.hideDetails} role="switch" aria-checked={app.vault.hideDetails} aria-label={t('hideDetails')} onclick={() => act.setHidden(!app.vault.hideDetails)}></button>
            </div>
            {#if app.vault.configured}
              {@render button(t('session'), t(app.vault.unlocked ? 'isUnlocked' : 'isLocked'), t(app.vault.unlocked ? 'lockNow' : 'unlockNotes'), act.toggleLock)}
              <h3 class="gt">{t('removePassword')}</h3>
              {@render button(t('removePassword'), t('removePasswordHint'), t('removeButton'), act.removePassword, true)}
            {/if}
          {:else if app.page === 'data'}
            <h3 class="gt">{t('backupTitle')}</h3>
            {@render button(t('backupFull'), t('backupHint'), t('backup'), act.backup)}
            {@render button(t('restoreTitle'), t('restoreHint'), t('chooseFile'), act.restoreBackup)}
            <h3 class="gt">{t('import')}</h3>
            {@render button(t('oldTitle'), t(oldHere ? 'oldFound' : 'oldHint'), t('importNow'), act.importOld)}
            <h3 class="gt">{t('resetTitle')}</h3>
            {@render button(t('resetSettings'), t('resetSettingsHint'), t('resetButton'), act.resetSettings)}
            {@render button(t('resetAll'), t('resetAllHint'), t('resetAllButton'), act.resetAll, true)}
          {:else}
            <h3 class="gt">Markdown MkII</h3>
            <div class="sw-r">{@render text(t('version'))}<span class="mut">{app.version}</span></div>
            <div class="sw-r">{@render text(t('edition'))}<span class="mut">Rust</span></div>
            {#if desktop}<div class="sw-r">{@render text(t('folder'), app.folder)}<button class="btn" onclick={() => act.copy(app.folder)}>{t('copy')}</button></div>{/if}
            <div class="sw-r">{@render text(t('privacy'), t('privacyText'))}</div>
            <div class="sw-r">{@render text(t('thirdParty'), t('thirdPartyText'))}</div>
            <h3 class="gt">{t('updates')}</h3>
            <div class="sw-r">
              {@render text(t('newVersion'), updateHint)}
              <button class="btn" disabled={app.updates === 'checking'} onclick={() => (app.update ? act.showUpdate() : act.checkUpdate())}>{t(app.update ? 'see' : 'checkNow')}</button>
            </div>
            {@render toggle('autoUpdate', t('autoUpdate'), t('autoUpdateHint'))}
            <div class="sw-r">
              {@render text(t('channel'), t('channelHint'))}
              <div class="opt" role="group" aria-label={t('channel')}>
                {#each ['stable', 'beta'] as const as value (value)}
                  <button class:on={channel === value} aria-pressed={channel === value} onclick={() => act.setChannel(value)}>{t(value === 'stable' ? 'stable' : 'beta')}</button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      {/key}
    </div>
  {/if}
</section>
