<script lang="ts">
  // Le bouton Filtres (badge du nombre appliqué), son panneau, et les filtres appliqués en
  // pastilles retirables, puis « Effacer les filtres ». Un clic hors du bouton et du panneau
  // ferme le panneau sans rien appliquer.
  import Icon from "@iconify/svelte";
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n/i18n";
  import TextButton from "$lib/components/ui/button/TextButton.svelte";
  import type { Pill } from "$lib/utils/listFilters";

  let {
    open = $bindable(false),
    count,
    pills,
    clearable = false,
    onclear,
    panel,
    extra,
  }: {
    open?: boolean;
    /** Filtres appliqués (badge). */
    count: number;
    pills: Pill[];
    /** « Effacer les filtres » visible (filtres ou recherche). */
    clearable?: boolean;
    onclear: () => void;
    /** Le panneau, rendu sous le bouton quand il est ouvert. */
    panel: Snippet;
    /** Après les pastilles (action propre à la vue). */
    extra?: Snippet;
  } = $props();

  let zone = $state<HTMLDivElement | null>(null);
  function onWindowPointer(e: PointerEvent) {
    if (open && zone && !zone.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onpointerdown={onWindowPointer} />

<div bind:this={zone} class="relative">
  <button type="button" aria-expanded={open} aria-haspopup="dialog" onclick={() => (open = !open)}
          class="h-9.5 px-3.5 rounded-full border inline-flex items-center gap-2 text-[13.5px] font-semibold cursor-pointer transition-colors
                 {count ? 'bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-gtx)' : 'border-(--rg-bd) text-(--rg-tx2) hover:border-(--rg-bd2) hover:text-(--rg-tx)'}">
    <Icon icon="material-symbols:filter-list-rounded" width="18" />
    {$t("filters.title")}
    {#if count}<span class="min-w-4.75 h-4.75 px-1.25 rounded-full grid place-items-center text-[11px] font-extrabold bg-(--rg-g) text-(--rg-on-g)">{count}</span>{/if}
  </button>
  {#if open}{@render panel()}{/if}
</div>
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
{@render extra?.()}
{#if clearable}
  <TextButton icon="material-symbols:filter-alt-off-outline-rounded" label={$t("genres_view.clear_filters")} labelClass="@max-3xl:hidden" onclick={onclear} />
{/if}
