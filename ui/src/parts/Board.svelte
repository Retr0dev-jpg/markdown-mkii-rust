<script lang="ts">
  import { EmptyState } from 'mkii-ui';

  import { tick } from '../lib/actions';
  import type { Task } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { pane } from '../lib/motion';

  /** One column for each heading with tasks, in the order of the note. */
  const columns = $derived.by(() => {
    const found = new Map<number | null, Task[]>();
    for (const task of app.outline.tasks) {
      const list = found.get(task.heading);
      if (list) list.push(task);
      else found.set(task.heading, [task]);
    }
    return [...found].map(([at, tasks]) => ({ at, name: (at !== null && app.outline.headings[at]?.text) || t('activities'), tasks }));
  });
</script>

<div class="bd" in:pane>
  {#each columns as c (c.at)}
    <section class="bc">
      <h3><span>{c.name}</span><span class="tally">{c.tasks.filter((k) => k.done).length}/{c.tasks.length}</span></h3>
      {#each c.tasks as k (k.line)}
        <label class={['bk', { done: k.done }]}><input class="ck" type="checkbox" checked={k.done} disabled={!app.editable} onchange={() => tick(k.line)} /><span class="tx">{k.text}</span></label>
      {/each}
    </section>
  {:else}
    <div class="none"><EmptyState text={t('noTasks')} /></div>
  {/each}
</div>
