import { createRawSnippet, mount, type Snippet, unmount } from 'svelte';

import Drawn from '../parts/Drawn.svelte';

/** A drawn note as the `body` of a question. `html` comes from `markdown::html`. `brief` is for a few lines. */
export const drawn = (html: string, brief = false): Snippet =>
  createRawSnippet(() => ({
    render: () => `<div class="drawn${brief ? ' brief' : ''}"></div>`,
    setup: (target) => {
      const part = mount(Drawn, { target, props: { html } });
      return () => void unmount(part);
    },
  }));
