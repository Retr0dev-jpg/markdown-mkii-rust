<script lang="ts">
  import { Anchor, Banner, Button, Column, Divider, EmptyState, Header, Icon, IconButton, Menu, MenuItem, MenuSeparator, shown, StatusLine, Tabs, ToolBar, ToolButton, viewport } from 'mkii-ui';
  import { onMount } from 'svelte';

  import { attach, format, move } from '../lib/actions';
  import type { Note } from '../lib/api';
  import { app, type View } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { noteScreen, pane } from '../lib/motion';
  import Board from './Board.svelte';
  import Locked from './Locked.svelte';
  import NoteMenu from './NoteMenu.svelte';
  import Panel from './Panel.svelte';
  import Preview from './Preview.svelte';

  /** Only the text and its tools: what is left when a keyboard takes almost the whole screen. */
  let { bare = false }: { bare?: boolean } = $props();

  const tel = $derived(viewport.kind === 'phone');
  const pc = $derived(viewport.kind === 'pc');
  const views = $derived((['write', 'split', 'read', 'board'] as View[]).filter((v) => !tel || v !== 'split').map((id) => ({ id, label: t(id) })));
  /** Two columns narrower than this are hard to read. */
  const COLUMNS = 560;
  let room = $state(0);
  const stacked = $derived(app.shown === 'split' && (app.settings.stacked || (room > 0 && room < COLUMNS)));
  const saved = $derived(app.saving === 'saved' ? t('saved') : app.saving === 'failed' ? t('notSaved') : t('saving'));

  const key = (id: string) => (pc ? shown(shortcut(id), language.current === 'it') : '');
  const hint = (name: string, id: string) => `${name}  ${key(id)}`.trim();
  /** The three headings of the menu are shown at their sizes: where rows are low, the first two are taller. */
  const sized = (height: number) => (viewport.touch ? undefined : `height:${height}px`);

  let source = $state<HTMLElement>();
  let preview = $state<Preview>();
  /** The side the user is moving: the other one follows. */
  let leader: 'text' | 'preview' | null = null;

  $effect(() => {
    source?.append(app.editor.view.dom);
    app.editor.view.requestMeasure();
  });

  const bottom = (el: HTMLElement) => el.scrollTop + el.clientHeight >= el.scrollHeight - 2;

  function fromText(): void {
    if (leader !== 'text' || !app.settings.syncScroll || app.shown !== 'split') return;
    preview?.scrollTo(bottom(app.editor.view.scrollDOM) ? Infinity : app.editor.top);
  }

  function fromPreview(line: number): void {
    if (leader !== 'preview' || !app.settings.syncScroll || app.shown !== 'split') return;
    const pane = app.editor.view.scrollDOM;
    if (line === Infinity) pane.scrollTop = pane.scrollHeight;
    else app.editor.scrollTo(line);
  }

  onMount(() => {
    const pane = app.editor.view.scrollDOM;
    pane.addEventListener('scroll', fromText, { passive: true });
    app.jump = (line) => {
      leader = null;
      if (app.showSource) app.editor.goTo(line);
      preview?.scrollTo(line);
      if (tel) app.panel = false;
    };
    return () => pane.removeEventListener('scroll', fromText);
  });

  const lead = (who: 'text' | 'preview') => ({
    onpointerenter: () => (leader = who),
    onwheel: () => (leader = who),
    ontouchstart: () => (leader = who),
    onkeydown: () => (leader = who),
  });

</script>

{#snippet tabs()}
  <!-- In the header of a narrow tablet the four of them barely fit. -->
  <Tabs items={views} value={app.shown} onchange={(view) => app.setView(view)} label={t('view')} fill={tel} narrow={viewport.kind === 'tablet' && viewport.narrow} />
{/snippet}

{#snippet buttons(note: Note)}
  {#if app.stale}
    <IconButton icon="refresh" label={t('refresh')} title={hint(t('refresh'), 'refresh')} onclick={() => app.draw(true)} />
  {/if}
  <IconButton label={t('favorite')} aria-pressed={note.favorite} onclick={() => app.patch([note.id], { favorite: !note.favorite })}>
    {#if note.favorite}<span class="star"><Icon name="star" filled /></span>{:else}<Icon name="star" />{/if}
  </IconButton>
  <IconButton icon="insp" label={t('notePanel')} title={t('notePanelHint')} on={app.panel} aria-expanded={app.panel} onclick={() => (app.panel = !app.panel)} />
  <Anchor><IconButton icon="more" label={t('moreActions')} menu="more" /><NoteMenu name="more" {note} /></Anchor>
{/snippet}

{#snippet open(note: Note)}
  <Column label={t('note')}>
    {#if bare}
      <!-- No head: the text has what the keyboard leaves. -->
    {:else if tel}
      <Header onback={() => app.toList()} backLabel={t('backToList')}>
        {#if app.status === 'ready'}<span class={['saved', { failed: app.saving === 'failed' }]} data-saving={app.saving}>{saved}</span>{/if}
        <span class="gap"></span>
        {@render buttons(note)}
      </Header>
      <div class="views">{@render tabs()}</div>
    {:else}
      <Header line>
        {@render tabs()}
        <span class="gap"></span>
        {@render buttons(note)}
      </Header>
    {/if}

    {#if note.state === 'trash'}
      <Banner icon="trash">
        {t('noteTrashed')}
        {#snippet action()}<Button onclick={() => move([note], 'trash')}>{t('restoreVersion')}</Button>{/snippet}
      </Banner>
    {/if}

    {#if app.showSource && app.editable}
      <ToolBar label={t('formatting')} keep>
        <Anchor>
          <ToolButton menu="headings">{t('headings')}</ToolButton>
          <Menu name="headings" label={t('headings')}>
            <MenuItem shortcut={key('h1')} style={sized(44)} onclick={format.h1}><span class="h1">{t('h1')}</span></MenuItem>
            <MenuItem shortcut={key('h2')} style={sized(40)} onclick={format.h2}><span class="h2">{t('h2')}</span></MenuItem>
            <MenuItem shortcut={key('h3')} onclick={format.h3}><span class="h3">{t('h3')}</span></MenuItem>
            <MenuItem onclick={format.plain}>{t('plain')}</MenuItem>
          </Menu>
        </Anchor>
        <Divider />
        <IconButton label={t('bold')} title={hint(t('bold'), 'bold')} onclick={format.bold}><b class="bold">B</b></IconButton>
        <IconButton label={t('italic')} title={hint(t('italic'), 'italic')} onclick={format.italic}><i class="italic">I</i></IconButton>
        <IconButton label={t('strike')} onclick={format.strike}><s class="strike">S</s></IconButton>
        <IconButton icon="pen" label={t('highlight')} onclick={format.highlight} />
        <IconButton icon="code" label={t('code')} onclick={format.code} />
        <Divider />
        <IconButton icon="checks" label={t('tasks')} onclick={format.tasks} />
        <IconButton icon="list" label={t('bullets')} onclick={format.bullets} />
        <IconButton icon="nums" label={t('numbers')} onclick={format.numbers} />
        <Divider />
        <IconButton icon="link" label={t('link')} title={hint(t('link'), 'link')} onclick={format.link} />
        <IconButton icon="table" label={t('table')} onclick={format.table} />
        <Anchor>
          <ToolButton menu="insert">{t('insert')}</ToolButton>
          <Menu name="insert" label={t('insert')}>
            <MenuItem icon="notes" onclick={format.noteLink}>{t('noteLink')}</MenuItem>
            <MenuItem icon="image" onclick={attach}>{t('attachment')}</MenuItem>
            <MenuItem icon="cite" onclick={format.quote}>{t('quote')}</MenuItem>
            <MenuItem icon="foot" onclick={format.footnote}>{t('footnote')}</MenuItem>
            <MenuSeparator />
            <MenuItem icon="info" onclick={format.callout}>{t('callout')}</MenuItem>
            <MenuItem icon="code" onclick={format.codeBlock}>{t('codeBlock')}</MenuItem>
            <MenuItem icon="sigma" onclick={format.formula}>{t('formula')}</MenuItem>
            <MenuItem icon="diagram" onclick={format.diagram}>{t('diagram')}</MenuItem>
            <MenuItem icon="minus" onclick={format.rule}>{t('rule')}</MenuItem>
            <MenuSeparator />
            <MenuItem icon="clock" onclick={format.dateTime}>{t('dateTime')}</MenuItem>
          </Menu>
        </Anchor>
      </ToolBar>
    {/if}

    <div class={['panes', { stack: stacked }]} data-surface="sheet" bind:clientWidth={room}>
      {#if app.status === 'locked'}<Locked />{/if}
      {#if app.showSource}<div class="src" role="presentation" bind:this={source} {...lead('text')} onfocusin={() => (app.typing = true)} onfocusout={() => (app.typing = false)} in:pane></div>{/if}
      {#if app.showPreview}<Preview bind:this={preview} onmove={fromPreview} {...lead('preview')} />{/if}
      {#if app.status === 'ready' && app.shown === 'board'}<Board />{/if}
    </div>

    {#if !tel && app.status === 'ready' && !viewport.low}
      <StatusLine>
        <span class={['state', { waiting: app.saving === 'pending', failed: app.saving === 'failed' }]} data-saving={app.saving}>
          <Icon name={app.saving === 'failed' ? 'info' : 'check'} small /><span>{saved}</span>
        </span>
        <span class="gap"></span>
        {#if app.showSource}<span>{t('line', { n: app.line + 1 })}</span>{/if}
        <span>{t('words', { n: app.outline.words })}</span>
        <span>{t('minutes', { n: Math.max(1, Math.round(app.outline.words / 200)) })}</span>
      </StatusLine>
    {/if}
  </Column>
  {#if app.panel && !app.focus && !bare}<Panel {note} />{/if}
{/snippet}

<main class="note" transition:noteScreen|global>
  {#if app.note && app.id}
    {@render open(app.note)}
  {:else}
    <EmptyState icon="notes" text={t('chooseNote')} />
  {/if}
</main>

<style>
  .gap {
    flex: 1;
  }

  /* The column of the note and, beside or over it, its panel. */
  .note {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    position: relative;
  }

  .views {
    flex: none;
    height: 48px;
    display: flex;
  }

  .saved {
    font-size: 12px;
    color: var(--ink2);
    white-space: nowrap;
  }

  .star {
    display: flex;
    color: var(--acc);
  }

  .state {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .state :global(.icon) {
    color: var(--acc);
    transition: opacity .2s var(--ease);
  }

  .waiting :global(.icon) {
    opacity: .35;
  }

  .failed,
  .failed :global(.icon) {
    color: var(--bad);
    font-weight: 600;
  }

  /* The headings of the menu, at their sizes. */
  .h1 {
    font-size: 21px;
    font-weight: 800;
    letter-spacing: -.02em;
  }

  .h2 {
    font-size: 18px;
    font-weight: 700;
  }

  .h3 {
    font-size: 15px;
    font-weight: 700;
  }

  :global([data-touch]) :is(.h1, .h2, .h3) {
    font-size: inherit;
  }

  .bold {
    font-weight: 800;
  }

  .italic {
    font-style: italic;
    font-weight: 600;
  }

  .strike {
    font-weight: 600;
  }
</style>
