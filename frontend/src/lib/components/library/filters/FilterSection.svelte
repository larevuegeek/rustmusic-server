<script lang="ts">
  // Une section du panneau Filtres : un titre discret, puis ses choix.
  import type { Snippet } from "svelte";
  // `accent` : l'aparté en vert (« 2 choisis »).
  let { title, aside = null, accent = false, children }: { title: string; aside?: string | null; accent?: boolean; children: Snippet } = $props();
</script>

<div class="px-5 pt-3">
  <div class="mb-1.5 flex items-baseline justify-between gap-2.5 text-xs font-semibold text-(--rg-mu)">
    <span>{title}</span>
    {#if aside}<span class="truncate {accent ? 'text-(--rg-gtx)' : ''}">{aside}</span>{/if}
  </div>
  {@render children()}
</div>
