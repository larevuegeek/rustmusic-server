<script lang="ts">
  // Curseur à crans « Masquer les petits … » : un seuil minimum, le libellé du seuil à droite,
  // les bornes dessous ; le résumé (gardés, masqués) vient de la page, en `children`.
  import type { Snippet } from "svelte";
  import { formatNumber } from "$lib/utils/format";
  import { t } from "$lib/i18n/i18n";

  let { steps, min, onchange, title, keepText, endText, aria, children }: {
    steps: number[];
    min: number;
    onchange: (min: number) => void;
    title: string;
    /** « Garde 5 albums et plus » */
    keepText: (n: number) => string;
    /** « 50 et plus », borne droite */
    endText: (n: number) => string;
    aria: string;
    children?: Snippet;
  } = $props();

  const last = $derived(steps.length - 1);
  const idx = $derived(Math.max(0, steps.findLastIndex((s) => s <= min)));
  const frac = $derived(last > 0 ? idx / last : 0);
  const texte = $derived(idx === 0 ? $t("genres_view.min_none") : keepText(steps[idx]));
</script>

<div class="px-5 pt-3">
  <div class="flex items-baseline justify-between gap-2.5">
    <span class="text-xs font-semibold text-(--rg-mu)">{title}</span>
    <span class="text-xs font-bold {idx === 0 ? 'text-(--rg-mu)' : 'text-(--rg-gtx)'}">{texte}</span>
  </div>
  <div class="relative h-7.5 mt-1">
    <div class="absolute left-2 right-2 top-3.25 h-1 rounded-full bg-(--rg-off)"></div>
    <div class="absolute left-2 top-3.25 h-1 rounded-full bg-(--rg-g)" style="width: calc((100% - 16px) * {frac})"></div>
    {#each steps as s, k (s)}
      <div class="absolute top-3.25 w-1 h-1 rounded-full {k <= idx ? 'bg-(--rg-g)' : 'bg-(--rg-bd2)'}"
           style="left: calc(8px + (100% - 16px) * {last ? k / last : 0} - 2px)"></div>
    {/each}
    <div class="absolute top-1.5 w-4.5 h-4.5 rounded-full bg-white pointer-events-none transition-[left] duration-150"
         style="left: calc(8px + (100% - 16px) * {frac} - 9px); box-shadow: 0 1px 4px rgba(0,0,0,.4), 0 0 0 3px {idx === 0 ? 'var(--rg-off)' : 'var(--rg-g)'}"></div>
    <input type="range" min="0" max={last} step="1" value={idx} disabled={last === 0} aria-label={aria} aria-valuetext={texte}
           class="absolute inset-0 w-full h-full m-0 opacity-0 cursor-pointer"
           oninput={(e) => onchange(steps[Number(e.currentTarget.value)] ?? 1)} />
  </div>
  <div class="flex justify-between px-0.5 text-[10.5px] text-(--rg-mu)">
    <span>{$t("genres_view.min_none")}</span><span>{endText(steps[last] ?? 1)}</span>
  </div>
  {#if children}
    <div class="mt-2 px-3 py-2 rounded-[10px] bg-(--rg-s2) text-xs leading-[1.45]">{@render children()}</div>
  {/if}
</div>
