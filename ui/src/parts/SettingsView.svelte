<script lang="ts">
  import { ACCENTS, acceptable, Button, combination, IconButton, type IconName, Segmented, SettingsGroup, SettingsRow, SettingsView, shown, Swatch, Switch, toasts, viewport } from 'mkii-ui';

  import * as act from '../lib/actions';
  import { launcherIcon } from '../lib/android';
  import { api, type Settings } from '../lib/api';
  import { app, type Page } from '../lib/app.svelte';
  import appIcons from '../lib/appicons.json';
  import { commands, shortcut } from '../lib/commands.svelte';
  import { type Key, language, t } from '../lib/i18n.svelte';
  import AppIcon from './AppIcon.svelte';

  const tel = $derived(viewport.kind === 'phone');
  const desktop = $derived(!viewport.mobile);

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
  const pages = $derived(PAGES.filter(([id]) => id !== 'keys' || desktop).map(([id, name, icon]) => ({ id, label: t(name), icon, news: id === 'about' && !!app.update })));

  type Toggle = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];
  type Value = string | number | boolean;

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

{#snippet toggle(key: Toggle, name: string, hint = '')}
  <SettingsRow title={name} {hint}>
    <Switch label={name} bind:checked={() => app.settings[key], (on) => void app.set({ [key]: on })} />
  </SettingsRow>
{/snippet}

{#snippet choice(key: keyof Settings, name: string, hint: string, options: [Value, string][])}
  <SettingsRow title={name} {hint} below>
    <Segmented label={name} options={options.map(([value, label]) => ({ value, label }))} value={app.settings[key] as Value} onchange={(value) => app.set({ [key]: value })} />
  </SettingsRow>
{/snippet}

{#snippet button(name: string, hint: string, label: string, run: () => unknown, danger = false)}
  <SettingsRow title={name} {hint}>
    <Button {danger} onclick={run}>{label}</Button>
  </SettingsRow>
{/snippet}

<SettingsView
  title={t('settings')}
  {pages}
  page={app.page}
  onpage={(id) => (app.page = id as Page)}
  bind:open={app.pageOpen}
  onback={() => (app.settingsOpen = false)}
  backLabel={t('backToNotes')}
  pageBackLabel={t('backToSettings')}
  arrows={false}
>
  {#if app.page === 'look'}
    <SettingsGroup title={t('colors')}>
      {@render choice('theme', t('theme'), t('themeHint'), [['auto', t('device')], ['light', t('light')], ['dark', t('dark')]])}
      <SettingsRow title={t('accent')} hint={t('accentHint')}>
        <span class="accents" role="group" aria-label={t('accent')}>
          {#each ACCENTS as a (a)}<Swatch accent={a} label={t(a)} picked={app.settings.accent === a} onclick={() => app.set({ accent: a })} />{/each}
        </span>
      </SettingsRow>
    </SettingsGroup>
    {#if launcherIcon.available}
      <SettingsGroup title={t('appIcon')}>
        <p class="about">{t('appIconHint')}</p>
        <div class="aics" role="group" aria-label={t('appIcon')}>
          {#each appIcons.icons as icon (icon.id)}
            <button type="button" class={{ on: appIcon === icon.id }} aria-pressed={appIcon === icon.id} aria-label={t(`icon_${icon.id}` as Key)} title={t(`icon_${icon.id}` as Key)} onclick={() => chooseIcon(icon.id)}><AppIcon {icon} /></button>
          {/each}
        </div>
      </SettingsGroup>
    {/if}
    <SettingsGroup title={t('lists')}>
      {@render choice('density', t('density'), t('densityHint'), [['comoda', t('roomy')], ['compatta', t('compact')]])}
    </SettingsGroup>
    <SettingsGroup title={t('motion')}>
      {@render toggle('animations', t('animations'), t('animationsHint'))}
    </SettingsGroup>
    {#if desktop}
      <SettingsGroup title={t('window')}>
        {@render toggle('rememberWindow', t('rememberWindow'), t('rememberWindowHint'))}
      </SettingsGroup>
    {/if}
    <SettingsGroup title={t('language')}>
      {@render choice('lang', t('language'), '', [['auto', t('device')], ['it', 'Italiano'], ['en', 'English']])}
    </SettingsGroup>
  {:else if app.page === 'editor'}
    <SettingsGroup title={t('text')}>
      {@render choice('fontSize', t('fontSize'), '', [[13, t('small')], [14, t('medium')], [15, t('large')], [17, t('huge')]])}
      {#if !tel}{@render toggle('lineNumbers', t('lineNumbers'), t('lineNumbersHint'))}{/if}
      {@render toggle('currentLine', t('currentLine'), t('currentLineHint'))}
      {@render toggle('wrap', t('wrap'), t('wrapHint'))}
    </SettingsGroup>
    {#if !tel}
      <SettingsGroup title={t('panels')}>
        {@render choice('stacked', t('viewSplit'), t('splitHint'), [[false, t('sideBySide')], [true, t('stacked')]])}
        {#if viewport.kind === 'pc'}{@render toggle('minimap', t('minimap'), t('minimapHint'))}{/if}
      </SettingsGroup>
    {/if}
  {:else if app.page === 'writing'}
    <SettingsGroup title={t('whileWriting')}>
      {@render toggle('spellcheck', t('spellcheck'), t('spellcheckHint'))}
      {@render toggle('closeBrackets', t('brackets'))}
      {@render toggle('typewriter', t('typewriter'), t('typewriterHint'))}
    </SettingsGroup>
    <SettingsGroup title={t('newNotes')}>
      {@render choice('template', t('template'), t('templateHint'), [['blank', t('blank')], ['starter', t('starter')], ['zettel', t('zettel')]])}
    </SettingsGroup>
  {:else if app.page === 'preview'}
    <SettingsGroup title={t('setPreview')}>
      {@render toggle('live', t('live'), t('liveHint'))}
      {#if !tel}{@render toggle('syncScroll', t('syncScroll'), t('syncScrollHint'))}{/if}
      {@render toggle('remoteImages', t('remote'), t('remoteHint'))}
    </SettingsGroup>
  {:else if app.page === 'export'}
    <SettingsGroup title="HTML">
      {@render choice('htmlDark', t('htmlTheme'), '', [[false, t('light')], [true, t('dark')]])}
      {@render toggle('htmlToc', t('htmlToc'), t('htmlTocHint'))}
    </SettingsGroup>
    <SettingsGroup title={t('notes')}>
      {@render button(t('exportAll'), t('exportAllHint'), t('export'), () => act.exportMarkdown(app.notes.filter((n) => n.state !== 'trash')))}
    </SettingsGroup>
  {:else if app.page === 'keys'}
    <SettingsGroup title={t('clickShortcut')}>
      {#each commands as c (c.id)}
        <SettingsRow title={t(c.name)} slim>
          <Button variant={app.listening === c.id ? 'main' : 'quiet'} onclick={() => (app.listening = app.listening === c.id ? null : c.id)} onkeydowncapture={(e) => listen(e, c.id)} onblur={() => (app.listening = null)}>
            {app.listening === c.id ? t('pressKeys') : shortcut(c.id) ? shown(shortcut(c.id), language.current === 'it') : t('noShortcut')}
          </Button>
        </SettingsRow>
      {/each}
      {@render button(t('resetShortcuts'), '', t('resetButton'), () => app.set({ shortcuts: {} }))}
    </SettingsGroup>
  {:else if app.page === 'labels'}
    {#each [{ kind: 'category' as const, name: t('categories'), list: app.categories, none: t('noCategories') }, { kind: 'tag' as const, name: t('tags'), list: app.tags, none: t('noTags') }] as group (group.kind)}
      <SettingsGroup title={group.name}>
        {#each group.list as [name, n] (name)}
          <SettingsRow title={group.kind === 'tag' ? `#${name}` : name} hint={t('noteCount', { n })}>
            <span class="acts">
              <Button onclick={() => act.renameLabel(group.kind, name)}>{t('rename')}</Button>
              <IconButton icon="trash" label="{t('remove')} {name}" title={t('remove')} onclick={() => act.removeLabel(group.kind, name)} />
            </span>
          </SettingsRow>
        {:else}
          <p class="about">{group.none}</p>
        {/each}
      </SettingsGroup>
    {/each}
  {:else if app.page === 'security'}
    <SettingsGroup title={t('unlocking')}>
      {@render button(t('password'), t('passwordHint'), t(app.vault.configured ? 'changePassword' : 'choosePassword'), act.changePassword)}
      {#if app.device}
        <SettingsRow title={t(desktop ? 'hello' : 'finger')} hint={t(desktop ? 'helloHint' : 'fingerHint')}>
          <!-- The system asks first: the switch shows what the archive says, not the touch. -->
          <Switch label={t(desktop ? 'hello' : 'finger')} bind:checked={() => app.vault.device, (on) => void act.setDevice(on)} />
        </SettingsRow>
      {/if}
      {#if app.vault.configured}
        {@render button(t('hintRow'), t('hintRowHint'), t(app.vault.hint ? 'hintChange' : 'hintSet'), act.setHint)}
        {@render button(t('recoverCode'), t('codeHint'), t('newCode'), act.newCode)}
      {/if}
    </SettingsGroup>
    <SettingsGroup title={t('locking')}>
      {@render choice('idleMinutes', t('autoLock'), t('autoLockHint'), [[1, '1'], [5, '5'], [15, '15'], [30, '30']])}
      <SettingsRow title={t('hideDetails')} hint={t('hideDetailsHint')}>
        <Switch label={t('hideDetails')} bind:checked={() => app.vault.hideDetails, (on) => void act.setHidden(on)} />
      </SettingsRow>
      {#if app.vault.configured}
        {@render button(t('session'), t(app.vault.unlocked ? 'isUnlocked' : 'isLocked'), t(app.vault.unlocked ? 'lockNow' : 'unlockNotes'), act.toggleLock)}
      {/if}
    </SettingsGroup>
    {#if app.vault.configured}
      <SettingsGroup title={t('removePassword')}>
        {@render button(t('removePassword'), t('removePasswordHint'), t('removeButton'), act.removePassword, true)}
      </SettingsGroup>
    {/if}
  {:else if app.page === 'data'}
    <SettingsGroup title={t('backupTitle')}>
      {@render button(t('backupFull'), t('backupHint'), t('backup'), act.backup)}
      {@render button(t('restoreTitle'), t('restoreHint'), t('chooseFile'), act.restoreBackup)}
    </SettingsGroup>
    <SettingsGroup title={t('import')}>
      {@render button(t('oldTitle'), t(oldHere ? 'oldFound' : 'oldHint'), t('importNow'), act.importOld)}
    </SettingsGroup>
    <SettingsGroup title={t('resetTitle')}>
      {@render button(t('resetSettings'), t('resetSettingsHint'), t('resetButton'), act.resetSettings)}
      {@render button(t('resetAll'), t('resetAllHint'), t('resetAllButton'), act.resetAll, true)}
    </SettingsGroup>
  {:else}
    <SettingsGroup title="Markdown MkII">
      <SettingsRow title={t('version')}><span class="value">{app.version}</span></SettingsRow>
      <SettingsRow title={t('edition')}><span class="value">Rust</span></SettingsRow>
      {#if desktop}<SettingsRow title={t('folder')} hint={app.folder}><Button onclick={() => act.copy(app.folder)}>{t('copy')}</Button></SettingsRow>{/if}
      <SettingsRow title={t('privacy')} hint={t('privacyText')} />
      <SettingsRow title={t('thirdParty')} hint={t('thirdPartyText')} />
    </SettingsGroup>
    <SettingsGroup title={t('updates')}>
      <SettingsRow title={t('newVersion')} hint={updateHint}>
        <Button disabled={app.updates === 'checking'} onclick={() => (app.update ? act.showUpdate() : act.checkUpdate())}>{t(app.update ? 'see' : 'checkNow')}</Button>
      </SettingsRow>
      {@render toggle('autoUpdate', t('autoUpdate'), t('autoUpdateHint'))}
      <SettingsRow title={t('channel')} hint={t('channelHint')} below>
        <Segmented label={t('channel')} options={[{ value: 'stable', label: t('stable') }, { value: 'beta', label: t('beta') }]} value={channel} onchange={(value) => act.setChannel(value)} />
      </SettingsRow>
    </SettingsGroup>
  {/if}
</SettingsView>

<style>
  .accents {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  /* A button and an icon button of one row, as far apart as the row keeps its parts. */
  .acts {
    display: flex;
    align-items: center;
    gap: 20px;
  }

  /* A fact of the row, in the weight of its name. */
  .value {
    font-weight: 600;
    font-size: 15px;
  }

  .about {
    color: var(--ink2);
    padding: 6px 0 14px;
  }

  /* The icons the app can have in the launcher of a phone. */
  .aics {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(56px, 1fr));
    gap: 14px;
    max-width: 560px;
    padding-bottom: 10px;
  }

  .aics button {
    border-radius: 30%;
    line-height: 0;
  }

  .aics :global(svg) {
    width: 100%;
    display: block;
  }

  .aics :global(.edge) {
    stroke: var(--fill2);
  }

  .aics .on {
    outline: 2px solid var(--ink);
    outline-offset: 3px;
  }
</style>
