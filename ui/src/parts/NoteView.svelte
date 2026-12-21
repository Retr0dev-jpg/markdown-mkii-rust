<script lang="ts">
  import { onMount } from 'svelte';

  import { attach, format, move } from '../lib/actions';
  import { app, type Menu, type View } from '../lib/app.svelte';
  import { shortcut } from '../lib/commands.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { shown } from '../lib/keys';
  import { noteScreen, pane, pop, shade } from '../lib/motion';
  import Board from './Board.svelte';
  import Icon from './Icon.svelte';
  import Locked from './Locked.svelte';
  import NoteMenu from './NoteMenu.svelte';
  import Panel from './Panel.svelte';
  import { popup } from './popup';
  import Preview from './Preview.svelte';

  const tel = $derived(app.kind === 'tel');
  const pc = $derived(app.kind === 'pc');
  const views = $derived((['write', 'split', 'read', 'board'] as View[]).filter((v) => !tel || v !== 'split'));
  /** Two columns narrower than this are hard to read. */
  const COLUMNS = 560;
  let room = $state(0);
  const stacked = $derived(app.shown === 'split' && (app.settings.stacked || (room > 0 && room < COLUMNS)));
  const saved = $derived(app.saving === 'saved' ? t('saved') : app.saving === 'failed' ? t('notSaved') : t('saving'));

  const key = (id: string) => (pc ? shown(shortcut(id), language.current === 'it') : '');
  const hint = (name: string, id: string) => `${name}  ${key(id)}`.trim();
  const toggle = (menu: Menu) => (app.menu = app.menu === menu ? null : menu);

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

  /** A button of the bar must not take the keyboard away from the text. */
  const keep = (e: MouseEvent) => e.preventDefault();
</script>

{#snippet tabs()}
  <div class="tabs" role="group" aria-label={t('view')}>
    {#each views as v (v)}
      <button class:on={app.shown === v} aria-pressed={app.shown === v} onclick={() => app.setView(v)}>{t(v)}</button>
    {/each}
  </div>
{/snippet}

<main class="main" transition:noteScreen|global>
  {#if app.note && app.id}
    {@const note = app.note}
    <div class="mc">
      <div class="nh">
        {#if tel}
          <button class="ib" aria-label={t('backToList')} onclick={() => app.toList()}><Icon name="back" /></button>
          {#if app.status === 'ready'}<span class="kb" class:warn={app.saving === 'failed'}>{saved}</span>{/if}
        {:else}
          {@render tabs()}
        {/if}
        <span class="sp"></span>
        {#if app.stale}
          <button class="ib" aria-label={t('refresh')} title={hint(t('refresh'), 'refresh')} onclick={() => app.draw(true)}><Icon name="refresh" /></button>
        {/if}
        <button class="ib" aria-label={t('favorite')} aria-pressed={note.favorite} title={t('favorite')} onclick={() => app.patch([note.id], { favorite: !note.favorite })}>
          {#if note.favorite}<span class="st2"><Icon name="star" filled /></span>{:else}<Icon name="star" />{/if}
        </button>
        <button class="ib" class:on={app.panel} aria-label={t('notePanel')} aria-expanded={app.panel} title={t('notePanelHint')} onclick={() => (app.panel = !app.panel)}>
          <Icon name="insp" />
        </button>
        <span class="an">
          <button class="ib" class:on={app.menu === 'more'} aria-label={t('moreActions')} aria-haspopup="menu" aria-expanded={app.menu === 'more'} title={t('moreActions')} onclick={() => toggle('more')}>
            <Icon name="more" />
          </button>
          {#if app.menu === 'more'}<NoteMenu {note} />{/if}
        </span>
      </div>
      {#if tel}{@render tabs()}{/if}

      {#if note.state === 'trash'}
        <div class="note-bar"><Icon name="trash" /><span class="sp">{t('noteTrashed')}</span><button class="btn" onclick={() => move([note], 'trash')}>{t('restoreVersion')}</button></div>
      {/if}

      {#if app.showSource && app.editable}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div class="fb" role="toolbar" aria-label={t('formatting')} onmousedown={keep}>
          <span class="an">
            <button class="tx2" class:on={app.menu === 'headings'} aria-haspopup="menu" aria-expanded={app.menu === 'headings'} onclick={() => toggle('headings')}><span>{t('headings')}</span><Icon name="down" small /></button>
            {#if app.menu === 'headings'}
              <div class="pop l" role="menu" use:popup transition:pop>
                <button class="mi m1" role="menuitem" onclick={format.h1}><span class="sp">{t('h1')}</span><span class="kb">{key('h1')}</span></button>
                <button class="mi m2" role="menuitem" onclick={format.h2}><span class="sp">{t('h2')}</span><span class="kb">{key('h2')}</span></button>
                <button class="mi m3" role="menuitem" onclick={format.h3}><span class="sp">{t('h3')}</span><span class="kb">{key('h3')}</span></button>
                <button class="mi" role="menuitem" onclick={format.plain}><span class="sp">{t('plain')}</span></button>
              </div>
            {/if}
          </span>
          <span class="vr"></span>
          <button class="ib g-b" aria-label={t('bold')} title={hint(t('bold'), 'bold')} onclick={format.bold}>B</button>
          <button class="ib g-i" aria-label={t('italic')} title={hint(t('italic'), 'italic')} onclick={format.italic}>I</button>
          <button class="ib g-s" aria-label={t('strike')} title={t('strike')} onclick={format.strike}>S</button>
          <button class="ib" aria-label={t('highlight')} title={t('highlight')} onclick={format.highlight}><Icon name="pen" /></button>
          <button class="ib" aria-label={t('code')} title={t('code')} onclick={format.code}><Icon name="code" /></button>
          <span class="vr"></span>
          <button class="ib" aria-label={t('tasks')} title={t('tasks')} onclick={format.tasks}><Icon name="checks" /></button>
          <button class="ib" aria-label={t('bullets')} title={t('bullets')} onclick={format.bullets}><Icon name="list" /></button>
          <button class="ib" aria-label={t('numbers')} title={t('numbers')} onclick={format.numbers}><Icon name="nums" /></button>
          <span class="vr"></span>
          <button class="ib" aria-label={t('link')} title={hint(t('link'), 'link')} onclick={format.link}><Icon name="link" /></button>
          <button class="ib" aria-label={t('table')} title={t('table')} onclick={format.table}><Icon name="table" /></button>
          <span class="an">
            <button class="tx2" class:on={app.menu === 'insert'} aria-haspopup="menu" aria-expanded={app.menu === 'insert'} onclick={() => toggle('insert')}><span>{t('insert')}</span><Icon name="down" small /></button>
            {#if app.menu === 'insert'}
              <div class="pop l" role="menu" use:popup transition:pop>
                <button class="mi" role="menuitem" onclick={format.noteLink}><Icon name="notes" /><span class="sp">{t('noteLink')}</span></button>
                <button class="mi" role="menuitem" onclick={attach}><Icon name="image" /><span class="sp">{t('attachment')}</span></button>
                <button class="mi" role="menuitem" onclick={format.quote}><Icon name="cite" /><span class="sp">{t('quote')}</span></button>
                <button class="mi" role="menuitem" onclick={format.footnote}><Icon name="foot" /><span class="sp">{t('footnote')}</span></button>
                <div class="ms"></div>
                <button class="mi" role="menuitem" onclick={format.callout}><Icon name="info" /><span class="sp">{t('callout')}</span></button>
                <button class="mi" role="menuitem" onclick={format.codeBlock}><Icon name="code" /><span class="sp">{t('codeBlock')}</span></button>
                <button class="mi" role="menuitem" onclick={format.formula}><Icon name="sigma" /><span class="sp">{t('formula')}</span></button>
                <button class="mi" role="menuitem" onclick={format.diagram}><Icon name="diagram" /><span class="sp">{t('diagram')}</span></button>
                <button class="mi" role="menuitem" onclick={format.rule}><Icon name="minus" /><span class="sp">{t('rule')}</span></button>
                <div class="ms"></div>
                <button class="mi" role="menuitem" onclick={format.dateTime}><Icon name="clock" /><span class="sp">{t('dateTime')}</span></button>
              </div>
            {/if}
          </span>
        </div>
      {/if}

      <div class="panes" class:stack={stacked} bind:clientWidth={room}>
        {#if app.status === 'locked'}<Locked />{/if}
        {#if app.showSource}<div class="src" role="presentation" bind:this={source} {...lead('text')} in:pane></div>{/if}
        {#if app.showPreview}<Preview bind:this={preview} onmove={fromPreview} {...lead('preview')} />{/if}
        {#if app.status === 'ready' && app.shown === 'board'}<Board />{/if}
      </div>

      {#if !tel && app.status === 'ready'}
        <div class="stat">
          <span class="sv" class:w={app.saving === 'pending'} class:warn={app.saving === 'failed'}><Icon name={app.saving === 'failed' ? 'info' : 'check'} small /><span>{saved}</span></span>
          <span class="sp"></span>
          {#if app.showSource}<span>{t('line', { n: app.line + 1 })}</span>{/if}
          <span>{t('words', { n: app.outline.words })}</span>
          <span>{t('minutes', { n: Math.max(1, Math.round(app.outline.words / 200)) })}</span>
        </div>
      {/if}
    </div>
    {#if app.panel && !app.focus}
      {#if tel}<button class="scrim d" aria-label={t('close')} transition:shade|global onclick={() => (app.panel = false)}></button>{/if}
      <Panel {note} />
    {/if}
  {:else}
    <div class="empty mid-page"><Icon name="notes" /><p>{t('chooseNote')}</p></div>
  {/if}
</main>
