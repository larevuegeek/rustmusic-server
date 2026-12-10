<script lang="ts">
  // Sous l'en-tête d'une fiche (genre, période, artiste) : les filtres reçus de la liste, en
  // pastilles retirables, puis un bouton pour revoir la fiche entière.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import type { Pill } from "$lib/utils/listFilters";

  let { pills, wholeLabel, onwhole }: { pills: Pill[]; wholeLabel: string; onwhole: () => void } = $props();
</script>

{#if pills.length}
  <div class="flex flex-wrap items-center gap-2">
    <span class="text-[13px] text-(--rg-mu)">{$t("genre_view.filtered_by")}</span>
    {#each pills as p (p.cle)}
      <span class="h-7.5 inline-flex items-center gap-1.5 pl-2.75 pr-1.5 rounded-full text-[12.5px] font-semibold whitespace-nowrap
                   bg-(--rg-gbg) border border-(--rg-gbd) text-(--rg-gtx)">
        {p.label}
        <button type="button" class="w-4.5 h-4.5 rounded-full flex items-center justify-center cursor-pointer bg-black/15 hover:bg-black/30"
                aria-label={$t("genres_view.remove", { name: p.label })} title={$t("genres_view.remove", { name: p.label })} onclick={p.retirer}>
          <Icon icon="material-symbols:close-rounded" width="12" />
        </button>
      </span>
    {/each}
    <button type="button" class="text-[13px] font-semibold text-(--rg-mu) hover:text-(--rg-tx) cursor-pointer" onclick={onwhole}>{wholeLabel}</button>
  </div>
{/if}
