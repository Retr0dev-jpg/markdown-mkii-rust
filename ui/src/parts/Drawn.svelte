<script lang="ts">
  /** A note drawn by `markdown::html`, to show somewhere else than the preview. */
  let { html }: { html: string } = $props();
</script>

<article class="doc">{@html html}</article>
