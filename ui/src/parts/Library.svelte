<script lang="ts">
  import { Chip, Chips, GroupName, NavItem, viewport } from 'mkii-ui';

  import { toggleLock } from '../lib/actions';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';

  // On a PC the frame draws the four sections itself, above these rows.
  const pc = $derived(viewport.kind === 'pc');
</script>

{#if !pc}
  {#each app.sections as s (s.id)}
    <NavItem label={t(s.name)} icon={s.icon} count={s.count || ''} selected={app.section === s.id && !app.settingsOpen} onclick={() => app.go(s.id)} />
  {/each}
{/if}
{#if app.categories.length}
  <GroupName roomy>{t('categories')}</GroupName>
  {#each app.categories as [name, n] (name)}
    <NavItem label={name} icon="folder" count={n} selected={app.section === `cat:${name}` && !app.settingsOpen} onclick={() => app.go(`cat:${name}`)} />
  {/each}
{/if}
{#if app.tags.length}
  <GroupName roomy>{t('tags')}</GroupName>
  <div class="tags">
    <Chips>
      {#each app.tags as [name] (name)}
        <Chip on={app.section === `tag:${name}`} onclick={() => app.go(app.section === `tag:${name}` ? 'all' : `tag:${name}`)}>#{name}</Chip>
      {/each}
    </Chips>
  </div>
{/if}
{#if !pc}
  <GroupName roomy>{t('protectedNotes')}</GroupName>
  <NavItem label={t(app.vault.unlocked ? 'lockNotes' : 'unlockNotes')} icon={app.vault.unlocked ? 'unlock' : 'lock'} onclick={toggleLock} />
{/if}

<style>
  .tags {
    padding: 0 10px;
  }
</style>
