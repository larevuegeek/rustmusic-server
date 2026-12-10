<script lang="ts">
  // Un bloc de la grille de l'accueil, comme RustMusic 0.5.3 (HomeBlock) : en mode
  // « Personnaliser », poignée à glisser, tailles S M L XL, sous-titres, masquer, poignées de largeur
  // (bord droit) et de hauteur (bord bas, double-clic : automatique), bulle du geste.
  import Icon from "@iconify/svelte";
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n/i18n";
  import { SIZES, span as spanOf, type Size } from "$lib/config/homeLayout";
  import type { HomeWidget } from "$lib/config/homeWidgets";
  import { isButtonShown, toggleShown } from "$lib/config/shownButtons";
  import { settingsStore } from "$lib/stores/settings/settings.store";

  let {
    key,
    label,
    size,
    span,
    cols,
    height,
    alone,
    editing,
    glow = false,
    dragging = false,
    hint = null,
    bubble = null,
    children,
    onsize,
    onhide,
    ondragstart,
    onresize,
    onresetheight,
  }: {
    key: HomeWidget;
    label: string;
    size: Size;
    span: number;
    cols: number;
    height: number | undefined;
    alone: boolean;
    editing: boolean;
    glow?: boolean;
    dragging?: boolean;
    /** Côté où le bloc glissé sera déposé. */
    hint?: "left" | "right" | "top" | "bottom" | null;
    bubble?: string | null;
    children: Snippet;
    onsize: (s: Size) => void;
    onhide: () => void;
    ondragstart: (e: PointerEvent) => void;
    onresize: (axis: "width" | "height", e: PointerEvent, block: HTMLElement) => void;
    onresetheight: () => void;
  } = $props();

  let el = $state<HTMLElement>();

  function sizeTitle(s: Size): string {
    const n = spanOf(s, cols);
    if (s === "XL") return $t("home.size_full");
    return n === 1 ? $t("home.size_s") : $t("home.size_n").replace("{n}", String(n));
  }

  // Les blocs dont le titre porte une phrase : un bouton l'affiche ou la masque, pour
  // toutes les sections à la fois (même réglage qu'Apparence › Boutons affichés).
  const AVEC_SOUS_TITRE: HomeWidget[] = ["for_you", "custom_mixes", "decades", "playlists"];
  const sousTitres = $derived(isButtonShown($settingsStore, "home_subtitles"));
  function toggleSousTitres() {
    const ecrire = toggleShown($settingsStore, "home_subtitles");
    if (ecrire) settingsStore.set(...ecrire);
  }

  const style = $derived(`grid-column: span ${span} / span ${span};${height ? ` height: ${height}px;` : ""}`);
  const poignee = "absolute z-20 rounded-full transition-opacity bg-accent-500 ring-3 ring-(--c-fond) opacity-50 hover:opacity-100 touch-none";
</script>

{#if editing}
  <div bind:this={el} data-home-block={key} data-alone={alone ? "1" : undefined} {style}
       class="relative min-w-0 flex flex-col rounded-[22px] pt-14 px-3.5 pb-3.5 border-[1.5px] transition-[border-color,opacity]
              bg-(--rg-creux) border-(--rg-bd2) hover:border-accent-500/60 shadow-[0_10px_30px_rgba(0,0,0,0.14)] dark:shadow-[0_10px_30px_rgba(0,0,0,0.4)]"
       class:self-start={height !== undefined} class:opacity-40={dragging}>
    {#if glow}
      <div class="absolute -inset-px rounded-[22px] border-2 border-accent-500 shadow-[0_0_40px_rgba(34,197,94,0.35)] pointer-events-none"></div>
    {/if}
    {#if hint}
      <div class="absolute z-30 rounded-full bg-accent-500 pointer-events-none
                  {hint === 'left' ? '-left-[9px] top-3 bottom-3 w-1' : hint === 'right' ? '-right-[9px] top-3 bottom-3 w-1' : hint === 'top' ? '-top-[9px] left-3 right-3 h-1' : '-bottom-[9px] left-3 right-3 h-1'}"></div>
    {/if}

    <div class="@container flex-1 min-h-0 flex flex-col overflow-hidden pointer-events-none">
      {@render children()}
    </div>

    <button type="button" title={$t("home.customize_help")} onpointerdown={ondragstart}
            class="absolute left-2.5 top-2.5 h-8 flex items-center gap-1.5 pl-1.5 pr-3 rounded-full cursor-grab active:cursor-grabbing touch-none
                   text-[12px] font-bold whitespace-nowrap bg-(--rg-carte) border border-(--rg-bd) text-(--rg-tx) shadow-[0_6px_18px_rgba(0,0,0,0.16)]">
      <Icon icon="material-symbols:drag-indicator" width="17" class="text-(--rg-mu)" />
      <span>{label}</span>
    </button>

    <div role="radiogroup" class="absolute right-2.5 top-2.5 h-8 flex items-center gap-0.5 p-0.75 rounded-full
                bg-(--rg-carte) border border-(--rg-bd) shadow-[0_6px_18px_rgba(0,0,0,0.16)]">
      {#each SIZES as s (s)}
        {#if size === s}
          <span role="radio" aria-checked="true" title={sizeTitle(s)}
                class="h-6 min-w-7 px-2 flex items-center justify-center rounded-full text-[11px] font-extrabold bg-accent-500 text-(--rg-on-g)">{s}</span>
        {:else if spanOf(s, 4) > cols && s !== "XL"}
          <span role="radio" aria-checked="false" aria-disabled="true"
                class="h-6 min-w-7 px-2 flex items-center justify-center rounded-full text-[11px] font-extrabold text-(--rg-mu) opacity-30">{s}</span>
        {:else}
          <button type="button" role="radio" aria-checked="false" title={sizeTitle(s)} onclick={() => onsize(s)}
                  class="h-6 min-w-7 px-2 flex items-center justify-center rounded-full text-[11px] font-extrabold cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)">{s}</button>
        {/if}
      {/each}
      <span class="w-px h-4 mx-0.5 bg-(--rg-bd)"></span>
      {#if AVEC_SOUS_TITRE.includes(key)}
        {@const bulle = sousTitres ? $t("home.subtitles_hide") : $t("home.subtitles_show")}
        <button type="button" title={bulle} aria-label={bulle} aria-pressed={sousTitres} onclick={toggleSousTitres}
                class="w-6.5 h-6.5 flex items-center justify-center rounded-full cursor-pointer transition-colors hover:bg-(--rg-s2)
                       {sousTitres ? 'text-(--rg-mu) hover:text-(--rg-tx)' : 'text-(--rg-gtx)'}">
          <Icon icon={sousTitres ? "material-symbols:subtitles-outline-rounded" : "material-symbols:subtitles-off-outline-rounded"} width="15" />
        </button>
      {/if}
      <button type="button" title={$t("home.widget_hide")} aria-label={$t("home.widget_hide")} onclick={onhide}
              class="w-6.5 h-6.5 flex items-center justify-center rounded-full cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)">
        <Icon icon="material-symbols:visibility-off-outline-rounded" width="15" />
      </button>
    </div>

    {#if cols > 1}
      <button type="button" title={$t("home.resize_width")} aria-label={$t("home.resize_width")}
              class="{poignee} -right-[7px] top-1/2 -mt-7 w-3 h-14 cursor-ew-resize"
              onpointerdown={(e) => el && onresize("width", e, el)}></button>
    {/if}
    <button type="button" title={$t("home.resize_height")} aria-label={$t("home.resize_height")}
            class="{poignee} -bottom-[7px] left-1/2 -ml-7 w-14 h-3 cursor-ns-resize" class:opacity-90={height !== undefined}
            onpointerdown={(e) => el && onresize("height", e, el)} ondblclick={onresetheight}></button>

    {#if bubble}
      <div class="absolute right-3.5 bottom-3 px-2.5 py-1 rounded-full text-[12px] font-extrabold whitespace-nowrap bg-accent-500 text-(--rg-on-g)">{bubble}</div>
    {/if}
  </div>
{:else}
  <div class="@container relative min-w-0 flex flex-col" {style}
       class:self-start={height !== undefined} class:overflow-hidden={height !== undefined}>
    {@render children()}
  </div>
{/if}
