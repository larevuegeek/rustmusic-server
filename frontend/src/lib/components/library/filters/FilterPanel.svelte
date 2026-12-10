<script lang="ts">
  // Panneau Filtres d'une liste (Genres, Albums, Morceaux, Artistes, Années) : en-tête avec le
  // nombre retenu en direct, les sections, puis « Tout effacer » et le bouton vert qui applique.
  // Le brouillon vit dans la page appelante ; Échap ferme sans rien appliquer.
  import Icon from "@iconify/svelte";
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n/i18n";

  let {
    summary,
    applyLabel,
    applyDisabled = false,
    onclear,
    onapply,
    onclose,
    children,
  }: {
    /** « 12 albums sur 615 » : à droite du titre. */
    summary: string;
    applyLabel: string;
    applyDisabled?: boolean;
    onclear: () => void;
    onapply: () => void;
    onclose: () => void;
    children: Snippet;
  } = $props();

  // Hauteur : jusqu'au bas de la fenêtre, d'où que parte le panneau (le pied reste visible).
  let boite = $state<HTMLDivElement | null>(null);
  let hauteur = $state(0);
  function mesurer() {
    if (boite) hauteur = Math.max(240, window.innerHeight - boite.getBoundingClientRect().top - 16);
  }
  $effect(() => {
    mesurer();
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} onresize={mesurer} />

<div role="dialog" aria-label={$t("filters.title")} bind:this={boite} style:max-height={hauteur ? `${hauteur}px` : undefined}
     class="absolute z-40 top-full mt-2 left-0 w-130 max-w-[calc(100vw-2rem)] flex flex-col rounded-2xl overflow-hidden
            border border-(--rg-bd2) bg-(--rg-carte) shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
  <div class="shrink-0 flex items-baseline justify-between gap-3 px-5 pt-3.5 pb-1">
    <h3 class="text-sm font-bold text-(--rg-tx)">{$t("filters.title")}</h3>
    <span class="text-xs text-(--rg-mu) truncate">{summary}</span>
  </div>

  <div class="min-h-0 overflow-y-auto scrollbar-app pb-3">
    {@render children()}
  </div>

  <div class="shrink-0 flex items-center justify-between gap-3 px-5 py-2.5 border-t border-(--rg-bd)">
    <button type="button" class="text-[12.5px] font-semibold text-(--rg-mu) hover:text-(--rg-tx) cursor-pointer" onclick={onclear}>{$t("filters.clear_all")}</button>
    <button type="button" class="h-8 pl-3.5 pr-3 rounded-full inline-flex items-center gap-1.5 text-[12.5px] font-bold cursor-pointer bg-(--rg-g) text-(--rg-on-g)
                                 hover:brightness-110 disabled:opacity-40 disabled:cursor-default"
            disabled={applyDisabled} onclick={onapply}>
      {applyLabel}
      <Icon icon="material-symbols:arrow-forward-rounded" width="15" />
    </button>
  </div>
</div>
