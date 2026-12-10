<script lang="ts">
  // Les formats présents (FLAC, MP3…) en cartes, les plus répandus d'abord ; aussi les types
  // d'album (`label` les nomme, `cols` par ligne).
  import { formatNumber } from "$lib/utils/format";
  import { cardClass } from "./cards";

  let { items, selected, ontoggle, unit, label = (k) => k, cols = 5 }: {
    items: { key: string; count: number }[];
    selected: string[];
    ontoggle: (k: string) => void;
    unit: (n: number) => string;
    label?: (k: string) => string;
    cols?: number;
  } = $props();
</script>

<div class="grid max-sm:grid-cols-3! gap-1.5" style="grid-template-columns: repeat({cols}, minmax(0, 1fr))">
  {#each items as f (f.key)}
    {@const on = selected.includes(f.key)}
    <!-- Une ligne : le nom, son nombre à droite ; « 12 albums » en info-bulle. -->
    <button type="button" aria-pressed={on} disabled={!f.count && !on} title={`${label(f.key)} · ${unit(f.count)}`}
            class="min-w-0 h-8.5 px-2.5 flex items-center justify-between gap-1.5 {cardClass(on)}"
            onclick={() => ontoggle(f.key)}>
      <span class="truncate text-[13px] font-bold text-(--rg-tx)">{label(f.key)}</span>
      <span class="text-[11px] tabular-nums text-(--rg-mu)">{formatNumber(f.count)}</span>
    </button>
  {/each}
</div>
