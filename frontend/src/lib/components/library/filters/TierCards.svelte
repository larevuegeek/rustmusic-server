<script lang="ts">
  // Les cinq niveaux de qualité en cartes compactes : badge et nombre, puis le nom ; le détail
  // (« 12 albums », règle du niveau) en info-bulle.
  import { t } from "$lib/i18n/i18n";
  import { tierByKey } from "$lib/utils/quality";
  import { GENRE_TIERS, type GenreTier } from "$lib/utils/genreFilter";
  import { formatNumber } from "$lib/utils/format";
  import { cardClass } from "./cards";

  let { counts, selected, ontoggle, unit }: {
    counts: Record<GenreTier, number>;
    selected: GenreTier[];
    ontoggle: (k: GenreTier) => void;
    /** « 12 albums » sous chaque carte. */
    unit: (n: number) => string;
  } = $props();
</script>

<div class="grid grid-cols-5 max-sm:grid-cols-3 gap-1.5">
  {#each GENRE_TIERS as q (q)}
    {@const on = selected.includes(q)}
    {@const tier = tierByKey(q)}
    <button type="button" aria-pressed={on} disabled={!counts[q] && !on} title={`${unit(counts[q])} · ${$t(`quality_view.rule_${q}`)}`}
            class="min-w-0 px-2.5 py-1.5 flex flex-col gap-0.5 {cardClass(on)}"
            onclick={() => ontoggle(q)}>
      <span class="flex items-baseline justify-between gap-1.5">
        <span class="text-[13.5px] font-extrabold tracking-[.02em] text-[oklch(0.5_0.13_var(--h))] dark:text-[oklch(0.8_0.13_var(--h))]"
              style="--h: {tier?.hue ?? 0}">{tier?.badge}</span>
        <span class="text-[11px] tabular-nums text-(--rg-mu)">{formatNumber(counts[q])}</span>
      </span>
      <span class="truncate text-[11px] font-semibold">{$t(`quality_view.tier_${q}`)}</span>
    </button>
  {/each}
</div>
