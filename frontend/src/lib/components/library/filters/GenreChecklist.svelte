<script lang="ts">
  // Genres du panneau Filtres : un champ d'une ligne (les genres choisis, sinon une invite) ;
  // au clic, la liste à cocher s'ouvre par-dessus le panneau, sans le pousser. Le champ de
  // recherche resserre (sans casse ni accents) ; les genres cochés à l'ouverture viennent en
  // tête, puis les plus fournis. Échap ou un clic à côté referme la liste, pas le panneau.
  import { tick } from "svelte";
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";

  let { items, selected, ontoggle }: { items: { key: string; count: number }[]; selected: string[]; ontoggle: (k: string) => void } = $props();

  let ouvert = $state(false);
  let q = $state("");
  let declencheur = $state<HTMLButtonElement | null>(null);
  let liste = $state<HTMLDivElement | null>(null);
  let champ = $state<HTMLInputElement | null>(null);
  // Position fixe : le corps du panneau défile et couperait une liste placée dedans.
  let place = $state({ left: 0, top: 0, width: 0, maxH: 320, dessus: false });

  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const pris = (k: string) => selected.some((x) => x.toLowerCase() === k.toLowerCase());
  // L'ordre ne bouge pas à chaque clic : seuls les choix de l'ouverture remontent.
  let enTete = $state(new Set<string>());
  const ordonnes = $derived([...items].sort((a, b) => Number(enTete.has(b.key.toLowerCase())) - Number(enTete.has(a.key.toLowerCase()))));
  const montres = $derived(q.trim() ? ordonnes.filter((g) => fold(g.key).includes(fold(q.trim()))) : ordonnes);
  const resume = $derived(
    selected.length ? items.filter((g) => pris(g.key)).map((g) => g.key).join(", ") || selected.join(", ") : $t("filters.genres_pick", { n: formatNumber(items.length) }),
  );

  function placer() {
    if (!declencheur) return;
    const r = declencheur.getBoundingClientRect();
    const sous = window.innerHeight - r.bottom - 12;
    const dessus = sous < 220 && r.top > sous;
    place = { left: r.left, top: dessus ? r.top - 4 : r.bottom + 4, width: r.width, maxH: Math.min(320, dessus ? r.top - 12 : sous), dessus };
  }
  async function ouvrir() {
    enTete = new Set(selected.map((x) => x.toLowerCase()));
    q = "";
    placer();
    ouvert = true;
    await tick();
    champ?.focus();
  }
  function fermer() {
    ouvert = false;
    declencheur?.focus();
  }
  function auClicDehors(e: PointerEvent) {
    const cible = e.target as Node;
    if (ouvert && !liste?.contains(cible) && !declencheur?.contains(cible)) ouvert = false;
  }
  function auClavier(e: KeyboardEvent) {
    if (e.key === "Escape") {
      // Le panneau se fermerait aussi : seule la liste se ferme.
      e.stopPropagation();
      fermer();
    }
  }
</script>

<svelte:window onpointerdown={auClicDehors} onresize={() => ouvert && placer()} />
<!-- Le corps du panneau défile : la liste suit son champ. -->
<svelte:document onscrollcapture={(e) => ouvert && !liste?.contains(e.target as Node) && placer()} />

<button type="button" bind:this={declencheur} aria-haspopup="listbox" aria-expanded={ouvert} onclick={() => (ouvert ? fermer() : ouvrir())}
        class="w-full h-8.5 px-3 flex items-center gap-2 rounded-xl border-[1.5px] text-left cursor-pointer transition-colors
               {selected.length ? 'bg-(--rg-gbg) border-(--rg-gbd)' : 'bg-(--rg-s2) border-transparent hover:border-(--rg-bd2)'}">
  <Icon icon="material-symbols:sell-outline" width="15" class="shrink-0 {selected.length ? 'text-(--rg-gtx)' : 'text-(--rg-mu)'}" />
  <span class="flex-1 truncate text-[13px] {selected.length ? 'font-semibold text-(--rg-tx)' : 'text-(--rg-mu)'}">{resume}</span>
  <Icon icon="material-symbols:expand-more-rounded" width="18" class="shrink-0 text-(--rg-mu) transition-transform {ouvert ? 'rotate-180' : ''}" />
</button>

{#if ouvert}
  <div bind:this={liste} role="listbox" aria-multiselectable="true" aria-label={$t("filters.genres")} tabindex="-1" onkeydown={auClavier}
       class="fixed z-60 flex flex-col rounded-xl overflow-hidden border border-(--rg-bd2) bg-(--rg-carte) shadow-[0_18px_40px_rgba(0,0,0,0.5)]
              {place.dessus ? '-translate-y-full' : ''}"
       style:left="{place.left}px" style:top="{place.top}px" style:width="{place.width}px" style:max-height="{place.maxH}px">
    <label class="shrink-0 flex items-center gap-2 h-8.5 px-3 border-b border-(--rg-bd) bg-(--rg-s2)">
      <Icon icon="material-symbols:search-rounded" width="16" class="shrink-0 text-(--rg-mu)" />
      <input type="search" bind:this={champ} bind:value={q} placeholder={$t("filters.genres_search_n", { n: formatNumber(items.length) })}
             class="flex-1 min-w-0 h-full bg-transparent border-0 p-0 text-[13px] text-(--rg-tx) placeholder:text-(--rg-mu) outline-none focus:ring-0" />
    </label>
    <div class="min-h-0 overflow-y-auto scrollbar-app py-0.5">
      {#each montres as g (g.key)}
        {@const on = pris(g.key)}
        <button type="button" role="option" aria-selected={on}
                class="w-full h-7.5 px-3 flex items-center gap-2.5 text-left cursor-pointer hover:bg-(--rg-hover)"
                onclick={() => ontoggle(g.key)}>
          <span class="w-4 h-4 shrink-0 rounded-[4px] flex items-center justify-center border-[1.5px]
                       {on ? 'bg-(--rg-g) border-(--rg-g) text-(--rg-on-g)' : 'border-(--rg-bd2)'}">
            {#if on}<Icon icon="material-symbols:check-rounded" width="13" />{/if}
          </span>
          <span class="flex-1 truncate text-[13px] {on ? 'font-semibold text-(--rg-tx)' : 'text-(--rg-tx2)'}">{g.key}</span>
          <span class="text-[11px] tabular-nums text-(--rg-mu)">{formatNumber(g.count)}</span>
        </button>
      {:else}
        <p class="px-3 py-2 text-xs text-(--rg-mu)">{$t("filters.no_genre_match")}</p>
      {/each}
    </div>
  </div>
{/if}
