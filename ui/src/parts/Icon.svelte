<script lang="ts">
  import { icons, type IconName } from '../lib/icons';

  let { name, small = false, filled = false }: { name: IconName; small?: boolean; filled?: boolean } = $props();
</script>

<svg class="i" class:s={small} class:f={filled} class:dots={name === 'more'} viewBox="0 0 24 24" aria-hidden="true"><path d={icons[name]} /></svg>
