<script lang="ts">
  import { Button, Chip, Chips, dialogs, EmptyState, GroupName, KeyValue, motion, Panel, Swatch, Switch, Tabs, toasts } from 'mkii-ui';

  import { addLabel, guard, openTitle, protect } from '../lib/actions';
  import { api, type Links, type Note, type Version } from '../lib/api';
  import { app, COLOURS, type PanelTab } from '../lib/app.svelte';
  import { fullDate } from '../lib/dates';
  import { drawn } from '../lib/drawn';
  import { language, t } from '../lib/i18n.svelte';

  let { note }: { note: Note } = $props();

  const { turn } = motion;
  const TABS: PanelTab[] = ['outline', 'links', 'versions', 'details'];
  const tabs = $derived(TABS.map((id) => ({ id, label: t(id) })));

  let links = $state.raw<Links>({ out: [], back: [] });
  let versions = $state.raw<Version[]>([]);

  const locked = $derived(app.status !== 'ready');

  // Both lists follow the note each time it is saved.
  $effect(() => {
    const { id } = note;
    void note.rev;
    if (locked) {
      links = { out: [], back: [] };
      versions = [];
    } else if (app.tab === 'links') {
      void guard(async () => {
        const found = await api.links(id);
        if (id === note.id) links = found;
      });
    } else if (app.tab === 'versions') {
      void guard(async () => {
        const found = await api.versions(id);
        if (id === note.id) versions = found;
      });
    }
  });

  const around = $derived.by(() => {
    const titles = [...new Set([...links.out, ...links.back].map((n) => n.title))].slice(0, 7);
    return titles.map((title, i) => {
      const angle = -Math.PI / 2 + (i * 2 * Math.PI) / titles.length + 0.5;
      const [x, y] = [Math.round(125 + 78 * Math.cos(angle)), Math.round(88 + 62 * Math.sin(angle))];
      return { title, x, y };
    });
  });

  async function show(version: Version): Promise<void> {
    await guard(async () => {
      const text = await api.versionText(note.id, version.id);
      const { html } = await api.render(text, app.look);
      await dialogs.ask({
        title: t('versionOf', { date: fullDate(version.at, language.current) }),
        body: drawn(html),
        size: 'wide',
        confirm: t('restoreVersion'),
        act: () => restore(version),
      });
    });
  }

  async function restore(version: Version): Promise<void> {
    await app.saver.flush();
    await api.versionRestore(note.id, version.id);
    await app.reload();
    toasts.say(t('versionRestored'));
  }

  const toggleTag = (tag: string) => app.patch([note.id], note.tags.includes(tag) ? { removeTags: [tag] } : { addTags: [tag] });

  /** Another tab starts from its top. */
  const fromTop = (page: HTMLElement) => void page.parentElement?.scrollTo(0, 0);
</script>

<Panel label={t('notePanel')} onclose={() => (app.panel = false)}>
  {#snippet header()}
    <Tabs items={tabs} value={app.tab} onchange={(tab) => (app.tab = tab)} label={t('notePanel')} fill tight />
  {/snippet}
  {#key app.tab}
    <div in:turn {@attach fromTop}>
      {#if app.tab === 'outline'}
        {#each app.outline.headings as h, i (i)}
          <button type="button" class="row level{Math.min(h.level, 3)}" onclick={() => app.jump(h.line)}><b>{'#'.repeat(Math.min(h.level, 3))}</b><span>{h.text}</span></button>
        {:else}
          <EmptyState text={t(locked ? 'lockedTitle' : 'noHeadings')} />
        {/each}
      {:else if app.tab === 'links'}
        {#if around.length}
          <div class="graph">
            <svg viewBox="0 0 250 190" role="img" aria-label={t('graph')}>
              <path class="edges" d={around.map((e) => `M125 92L${e.x} ${e.y}`).join('')} />
              <path class="nodes" d={around.map((e) => `M${e.x} ${e.y}h.01`).join('')} />
              <circle cx="125" cy="92" r="10" />
            </svg>
            {#each around as e (e.title)}
              <button type="button" class="node" tabindex="-1" style:left="{e.x - 46}px" style:top="{e.y + 8}px" onclick={() => openTitle(e.title)}>{e.title}</button>
            {/each}
          </div>
        {/if}
        {#each [{ name: t('linksOut'), list: links.out }, { name: t('linksIn'), list: links.back }] as group (group.name)}
          <GroupName roomy>{group.name}</GroupName>
          {#each group.list as n (n.title)}
            <button type="button" class={['row link', { missing: !n.id }]} onclick={() => (n.id ? app.open(n.id) : openTitle(n.title))}>{n.title}</button>
          {:else}
            <div class="row missing">{t('none')}</div>
          {/each}
        {/each}
      {:else if app.tab === 'versions'}
        <div class="version"><span><strong>{t('currentVersion')}</strong><span class="when">{fullDate(note.updated, language.current)}</span></span></div>
        {#each versions as v (v.id)}
          <div class="version">
            <button type="button" class="see" title={t('showVersion')} onclick={() => show(v)}><strong>{fullDate(v.at, language.current)}</strong><span class="when">{t('autosave')}</span></button>
            {#if app.editable}<Button onclick={() => guard(() => restore(v))}>{t('restoreVersion')}</Button>{/if}
          </div>
        {:else}
          <EmptyState text={t(locked ? 'lockedTitle' : 'noVersions')} />
        {/each}
      {:else if note.hidden && !app.vault.unlocked}
        <EmptyState text={t('lockedTitle')} />
      {:else}
        <div class="first"><GroupName first>{t('category')}</GroupName></div>
        <div class="chips">
          <Chips>
            {#each app.categories as [name] (name)}
              <Chip on={note.category === name} onclick={() => app.patch([note.id], { category: note.category === name ? '' : name })}>{name}</Chip>
            {/each}
            <Chip aria-label={t('addCategory')} title={t('addCategory')} onclick={() => addLabel('category', [note])}>+</Chip>
          </Chips>
        </div>
        <GroupName roomy>{t('tags')}</GroupName>
        <div class="chips">
          <Chips>
            {#each app.tags as [name] (name)}
              <!-- A tag written in the text is taken away there. -->
              <Chip on={note.tags.includes(name)} disabled={note.inlineTags.includes(name)} title={note.inlineTags.includes(name) ? t('inlineTag') : undefined} onclick={() => toggleTag(name)}>#{name}</Chip>
            {/each}
            <Chip aria-label={t('addTag')} title={t('addTag')} onclick={() => addLabel('tag', [note])}>+</Chip>
          </Chips>
        </div>
        <GroupName roomy>{t('color')}</GroupName>
        <div class="colours">
          {#each COLOURS as c (c)}
            <Swatch color={c || null} label={c ? t(c) : t('noColor')} picked={note.color === c} onclick={() => app.patch([note.id], { color: c })} />
          {/each}
        </div>
        <GroupName roomy>{t('note')}</GroupName>
        <KeyValue label={t('favorite')}>
          <Switch label={t('favorite')} bind:checked={() => note.favorite, (on) => void app.patch([note.id], { favorite: on })} />
        </KeyValue>
        <KeyValue label={t('withPassword')}>
          <!-- The answer comes from the archive, after a question: the switch shows the note, not the touch. -->
          <Switch label={t('withPassword')} bind:checked={() => note.protected, () => void protect([note])} />
        </KeyValue>
        <KeyValue label={t('modified')}>{fullDate(note.updated, language.current)}</KeyValue>
        <KeyValue label={t('created')}>{fullDate(note.created, language.current)}</KeyValue>
        {#if !locked}<KeyValue label={t('chars')}>{app.outline.chars}</KeyValue>{/if}
      {/if}
    </div>
  {/key}
</Panel>

<style>
  /* A heading of the outline, a linked note. */
  .row {
    display: flex;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    align-items: baseline;
    transition:
      background-color .12s var(--ease),
      color .12s var(--ease);
  }

  button.row:hover {
    background: var(--over);
  }

  .row b {
    font: 500 12px var(--mono);
    color: var(--acc);
    width: 26px;
    flex: none;
  }

  .level1 {
    font-weight: 700;
  }

  .level2 {
    font-weight: 500;
  }

  .level3 {
    color: var(--ink2);
  }

  .link {
    font-weight: 600;
  }

  .missing {
    color: var(--ink2);
  }

  /* The notes around this one. */
  .graph {
    position: relative;
    width: 250px;
    height: 190px;
    margin: 0 auto;
  }

  svg {
    width: 250px;
    height: 190px;
    display: block;
  }

  .edges {
    fill: none;
    stroke: var(--fill2);
    stroke-width: 2;
  }

  .nodes {
    fill: none;
    stroke: var(--ink2);
    stroke-width: 13;
    stroke-linecap: round;
  }

  circle {
    fill: var(--acc);
  }

  .node {
    position: absolute;
    width: 96px;
    margin-left: -2px;
    text-align: center;
    font-size: 12px;
    font-weight: 600;
    line-height: 1.3;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .node:hover {
    color: var(--acc);
  }

  /* A saved version: when it was made, and how to get it back. */
  .version {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 58px;
    padding: 4px 10px;
  }

  .version strong {
    font-weight: 600;
    display: block;
    transition: color .12s var(--ease);
  }

  .when {
    font-size: 13px;
    color: var(--ink2);
  }

  .see {
    flex: 1;
    border-radius: 8px;
    padding: 4px 0;
  }

  .see:hover strong {
    color: var(--acc);
  }

  .first {
    padding-top: 4px;
  }

  .chips {
    padding: 0 10px;
  }

  .colours {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 4px 10px;
  }

  :global([data-touch]) .row {
    padding: 12px 10px;
    font-size: 15px;
  }

  :global([data-kind='phone']) .version {
    font-size: 15px;
  }

  :global([data-kind='phone']) .colours {
    gap: 8px;
  }
</style>
