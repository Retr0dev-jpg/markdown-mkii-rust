<script lang="ts">
  import appIcons from '../lib/appicons.json';

  /** One icon of the app as a phone shows it. */
  let { icon }: { icon: (typeof appIcons.icons)[number] } = $props();

  const { signs, stroke, lift, drop } = appIcons;
</script>

<svg viewBox="0 0 96 96" aria-hidden="true">
  <rect class="edge" x=".5" y=".5" width="95" height="95" rx="29" fill={icon.back} />
  <g transform="translate(3.84 3.84) scale(.92)">
    {#if icon.shadow}
      <g transform="translate({lift} {lift})">
        <path d={signs.shadow} fill={icon.shadow} transform="translate({drop - lift} {drop - lift})" />
        <path d={signs.shadow} fill={icon.sign} />
      </g>
    {:else}
      <path d={signs.hand} fill="none" stroke={icon.sign} stroke-width={stroke} stroke-linecap="round" stroke-linejoin="round" />
    {/if}
  </g>
</svg>
