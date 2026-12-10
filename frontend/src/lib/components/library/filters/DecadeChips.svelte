<script lang="ts">
  // Décennies en puces, chacune avec son nombre d'éléments ; plusieurs choix possibles.
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { shortDecade } from "$lib/utils/period";
  import { BEFORE, FIRST_DECADE } from "$lib/utils/genreFilter";

  let { items, selected, ontoggle }: { items: { key: number; count: number }[]; selected: number[]; ontoggle: (k: number) => void } = $props();
  const label = (k: number) => (k === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : shortDecade(k));
</script>

<div class="flex flex-wrap gap-1.5">
  {#each items as d (d.key)}
    {@const on = selected.includes(d.key)}
    <button type="button" aria-pressed={on} title={d.key === BEFORE ? label(d.key) : $t("home.decade_name", { d: shortDecade(d.key) })}
            class="h-7 px-2.5 rounded-[9px] border inline-flex items-center gap-1.5 text-[13px] font-semibold cursor-pointer transition-colors
                   {on ? 'bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-gtx)' : 'bg-(--rg-s2) border-transparent text-(--rg-tx2) hover:border-(--rg-bd2)'}"
            onclick={() => ontoggle(d.key)}>
      <span>{label(d.key)}</span><span class="text-[11px] text-(--rg-mu)">{formatNumber(d.count)}</span>
    </button>
  {/each}
</div>
