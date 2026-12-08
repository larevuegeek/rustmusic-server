<script lang="ts">
  // Ligne d'un mix (vue liste de l'onglet Mix) : mosaïque du tirage du jour, type et nom,
  // artistes phares, nombre de titres et durée, actions au survol. Comme la carte, le tirage
  // ne se fait qu'à l'approche de l'écran ; un clic ouvre la fiche du mix (ou le coche en
  // sélection), le bouton ▶ le lance.
  import Icon from "@iconify/svelte";
  import { untrack } from "svelte";
  import { t } from "$lib/i18n/i18n";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import Menu from "$lib/components/ui/menu/Menu.svelte";
  import MenuItem from "$lib/components/ui/menu/MenuItem.svelte";
  import SelectionCheck from "$lib/components/ui/selection/SelectionCheck.svelte";
  import { draw, preview, generationMix, type SourceMix } from "$lib/stores/mix/mix.store";
  import { selectionStore } from "$lib/stores/library/selection.store";
  import { playMix, mixGroupKey, toggleMixSelection } from "$lib/actions/mix/MixAction";
  import type { ActionMix } from "$lib/components/mix/MixCard.svelte";
  import type { TrackListRow } from "$lib/types/response/library";

  let {
    libraryId,
    cle,
    source,
    type,
    nom,
    aide = "",
    h,
    court = "",
    actions = [],
  }: {
    libraryId: number;
    cle: string;
    source: SourceMix;
    type: string;
    nom: string;
    aide?: string;
    h: number;
    /** Millésime court (« 80s ») : posé sur la vignette d'un mix de décennie sans pochette. */
    court?: string;
    actions?: ActionMix[];
  } = $props();

  let liste = $state<TrackListRow[] | null>(null);
  let visible = $state(false);
  let menu = $state(false);

  $effect(() => {
    if (!visible) return;
    void $generationMix;
    const [id, c] = [libraryId, cle];
    const s = untrack(() => source);
    let perime = false;
    draw(id, c, s).then((l) => { if (!perime) liste = l; });
    return () => { perime = true; };
  });

  function whenVisible(noeud: HTMLElement) {
    const io = new IntersectionObserver((e) => {
      if (e.some((x) => x.isIntersecting)) {
        visible = true;
        io.disconnect();
      }
    }, { root: noeud.closest(".overflow-y-auto"), rootMargin: "400px" });
    io.observe(noeud);
    return { destroy: () => io.disconnect() };
  }

  const a = $derived(liste ? preview(liste, $t) : null);
  const selecting = $derived($selectionStore.active);
  const isSelected = $derived($selectionStore.groupes.has(mixGroupKey(libraryId, cle)));

  const lien = $derived(`/library/${libraryId}/mixes/${encodeURIComponent(cle)}`);
  function open(e: MouseEvent) {
    if (!selecting) return;
    e.preventDefault();
    toggleMixSelection(libraryId, cle, source);
  }

  function play() {
    if (liste?.length) playMix(liste, libraryId);
  }

  const act = "w-8.5 h-8.5 flex items-center justify-center rounded-[9px] cursor-pointer transition-colors text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx)";
</script>

<!-- Trait de séparation en ::before, comme les lignes de genres. -->
<div class="group relative flex items-center gap-2 pr-2 rounded-xl transition-colors
            before:absolute before:top-0 before:right-3 before:h-px [div+&]:before:bg-(--rg-line)
            hover:before:opacity-0 [&:hover+div]:before:opacity-0
            {selecting ? 'before:left-28' : 'before:left-19'}
            {isSelected ? 'bg-(--rg-creux-on)' : 'hover:bg-(--rg-carte)'}"
     use:whenVisible style="--h: {h}">
  <a href={lien} onclick={open} title={aide}
          class="flex-1 min-w-0 grid items-center gap-4.5 py-2 pl-2 text-left cursor-pointer
                 {selecting
                   ? 'grid-cols-[20px_56px_minmax(0,1.2fr)_minmax(0,1.4fr)_170px] max-[900px]:grid-cols-[20px_56px_minmax(0,1fr)]'
                   : 'grid-cols-[56px_minmax(0,1.2fr)_minmax(0,1.4fr)_170px] max-[900px]:grid-cols-[56px_minmax(0,1fr)]'}">
    {#if selecting}<SelectionCheck coche={isSelected} />{/if}

    <!-- Vignette : quatre pochettes du tirage, une seule, ou la teinte du mix. -->
    <div class="relative w-14 h-14 rounded-[9px] overflow-hidden shadow-[0_4px_12px_rgba(0,0,0,0.2)] dark:shadow-[0_4px_12px_rgba(0,0,0,0.35)]">
      {#if !a}
        <div class="absolute inset-0 bg-neutral-200 dark:bg-white/6 {visible ? 'animate-pulse' : ''}"></div>
      {:else if a.pochettes.length >= 4}
        <div class="absolute inset-0 grid grid-cols-2 grid-rows-2 gap-px bg-(--rg-bg)">
          {#each a.pochettes as p (p)}
            <CoverImg path={p} size="thumb" class="w-full h-full object-cover" />
          {/each}
        </div>
      {:else if a.pochettes.length > 0}
        <CoverImg path={a.pochettes[0]} size="thumb" class="absolute inset-0 w-full h-full object-cover" />
      {:else}
        <div class="bande-teintee absolute inset-0 flex items-end p-1.5">
          {#if court}<span class="text-[15px] font-black tracking-[-0.03em] leading-none text-white">{court}</span>{/if}
        </div>
      {/if}
    </div>

    <span class="flex flex-col min-w-0">
      <span class="accent-teinte text-[11px] font-bold uppercase tracking-[0.1em] truncate">{type}</span>
      <span class="text-base font-bold text-(--rg-tx) truncate">{nom}</span>
    </span>

    {#if a}
      <span class="truncate text-[13px] text-(--rg-mu) max-[900px]:hidden" title={a.description}>{a.description}</span>
      <span class="truncate text-[12.5px] tabular-nums text-(--rg-mu) max-[900px]:hidden">{a.meta}</span>
    {:else}
      <span class="h-3.5 w-3/5 rounded bg-neutral-200 dark:bg-white/6 max-[900px]:hidden {visible ? 'animate-pulse' : ''}"></span>
      <span class="h-3 w-2/5 rounded bg-neutral-200 dark:bg-white/6 max-[900px]:hidden {visible ? 'animate-pulse' : ''}"></span>
    {/if}
  </a>

  <div class="relative shrink-0 flex items-center gap-0.5 {selecting ? 'invisible' : ''}">
    <button type="button" onclick={play} disabled={!liste?.length} title={$t("mix_view.play")} aria-label={$t("mix_view.play")}
            class="{act} opacity-0 group-hover:opacity-100 focus-visible:opacity-100 disabled:invisible">
      <Icon icon="mynaui:play-solid" width="18" />
    </button>
    {#if actions.length > 0}
      <button type="button" onclick={() => (menu = !menu)} title={$t("mix_view.actions")} aria-label={$t("mix_view.actions")} aria-expanded={menu}
              class="{act} {menu ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'} focus-visible:opacity-100">
        <Icon icon="material-symbols:more-horiz" width="19" />
      </button>
      <Menu bind:open={menu} class="w-60">
        {#each actions as action (action.libelle)}
          <MenuItem icon={action.icone} danger={action.danger} onclick={() => { menu = false; action.agir(liste ?? []); }}>{action.libelle}</MenuItem>
        {/each}
      </Menu>
    {/if}
  </div>
</div>
