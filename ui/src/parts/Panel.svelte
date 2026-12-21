<script lang="ts">
  import { addLabel, guard, openTitle, protect } from '../lib/actions';
  import { api, type Links, type Note, type Version } from '../lib/api';
  import { app, COLOURS, type PanelTab } from '../lib/app.svelte';
  import { fullDate } from '../lib/dates';
  import { dialogs, toasts } from '../lib/dialog.svelte';
  import { language, t } from '../lib/i18n.svelte';
  import { panel, turn } from '../lib/motion';

  let { note }: { note: Note } = $props();

  const TABS: PanelTab[] = ['outline', 'links', 'versions', 'details'];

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
        html,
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
</script>

<aside class="insp" aria-label={t('notePanel')} transition:panel>
  <div class="tabs" role="group" aria-label={t('notePanel')}>
    {#each TABS as tab (tab)}
      <button class:on={app.tab === tab} aria-pressed={app.tab === tab} onclick={() => (app.tab = tab)}>{t(tab)}</button>
    {/each}
  </div>
  {#key app.tab}
    <div class="ib2" in:turn>
      {#if app.tab === 'outline'}
        {#each app.outline.headings as h, i (i)}
          <button class="oi l{Math.min(h.level, 3)}" onclick={() => app.jump(h.line)}><b>{'#'.repeat(Math.min(h.level, 3))}</b><span>{h.text}</span></button>
        {:else}
          <div class="empty">{t(locked ? 'lockedTitle' : 'noHeadings')}</div>
        {/each}
      {:else if app.tab === 'links'}
        {#if around.length}
          <div class="graph">
            <svg class="gr" viewBox="0 0 250 190" role="img" aria-label={t('graph')}>
              <path class="e" d={around.map((e) => `M125 92L${e.x} ${e.y}`).join('')} />
              <path class="n" d={around.map((e) => `M${e.x} ${e.y}h.01`).join('')} />
              <circle cx="125" cy="92" r="10" />
            </svg>
            {#each around as e (e.title)}
              <button class="gn el" tabindex="-1" style:left="{e.x - 46}px" style:top="{e.y + 8}px" onclick={() => openTitle(e.title)}>{e.title}</button>
            {/each}
          </div>
        {/if}
        {#each [{ name: t('linksOut'), list: links.out }, { name: t('linksIn'), list: links.back }] as group (group.name)}
          <div class="sl">{group.name}</div>
          {#each group.list as n (n.title)}
            <button class="oi go" class:mut={!n.id} onclick={() => (n.id ? app.open(n.id) : openTitle(n.title))}>{n.title}</button>
          {:else}
            <div class="oi mut">{t('none')}</div>
          {/each}
        {/each}
      {:else if app.tab === 'versions'}
        <div class="kv tall"><span><strong>{t('currentVersion')}</strong><span class="mut">{fullDate(note.updated, language.current)}</span></span></div>
        {#each versions as v (v.id)}
          <div class="kv tall">
            <button class="vs" title={t('showVersion')} onclick={() => show(v)}><strong>{fullDate(v.at, language.current)}</strong><span class="mut">{t('autosave')}</span></button>
            {#if app.editable}<button class="btn" onclick={() => guard(() => restore(v))}>{t('restoreVersion')}</button>{/if}
          </div>
        {:else}
          <div class="empty">{t(locked ? 'lockedTitle' : 'noVersions')}</div>
        {/each}
      {:else if note.hidden && !app.vault.unlocked}
        <div class="empty">{t('lockedTitle')}</div>
      {:else}
        <div class="sl top-sl">{t('category')}</div>
        <div class="chips">
          {#each app.categories as [name] (name)}
            <button class="chip" class:on={note.category === name} aria-pressed={note.category === name} onclick={() => app.patch([note.id], { category: note.category === name ? '' : name })}>{name}</button>
          {/each}
          <button class="chip" aria-label={t('addCategory')} title={t('addCategory')} onclick={() => addLabel('category', [note])}>+</button>
        </div>
        <div class="sl">{t('tags')}</div>
        <div class="chips">
          {#each app.tags as [name] (name)}
            {@const inline = note.inlineTags.includes(name)}
            <button class="chip" class:on={note.tags.includes(name)} aria-pressed={note.tags.includes(name)} disabled={inline} title={inline ? t('inlineTag') : undefined} onclick={() => toggleTag(name)}>#{name}</button>
          {/each}
          <button class="chip" aria-label={t('addTag')} title={t('addTag')} onclick={() => addLabel('tag', [note])}>+</button>
        </div>
        <div class="sl">{t('color')}</div>
        <div class="chips dots-row">
          {#each COLOURS as c (c)}
            {@const name = c ? t(c) : t('noColor')}
            <button class="dot c-{c || 'no'}" class:pk={note.color === c} aria-label={name} aria-pressed={note.color === c} title={name} onclick={() => app.patch([note.id], { color: c })}></button>
          {/each}
        </div>
        <div class="sl">{t('note')}</div>
        <div class="kv">
          <span>{t('favorite')}</span>
          <button class="sw" class:on={note.favorite} role="switch" aria-checked={note.favorite} aria-label={t('favorite')} onclick={() => app.patch([note.id], { favorite: !note.favorite })}></button>
        </div>
        <div class="kv">
          <span>{t('withPassword')}</span>
          <button class="sw" class:on={note.protected} role="switch" aria-checked={note.protected} aria-label={t('withPassword')} onclick={() => protect([note])}></button>
        </div>
        <div class="kv"><span>{t('modified')}</span><span class="mut">{fullDate(note.updated, language.current)}</span></div>
        <div class="kv"><span>{t('created')}</span><span class="mut">{fullDate(note.created, language.current)}</span></div>
        {#if !locked}<div class="kv"><span>{t('chars')}</span><span class="mut">{app.outline.chars}</span></div>{/if}
      {/if}
    </div>
  {/key}
</aside>
