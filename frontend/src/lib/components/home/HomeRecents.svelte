<script lang="ts">
  // « Récemment joués » de l'accueil, comme RustMusic 0.5.3 (HomeRecents) : les albums
  // écoutés en lignes compactes, une colonne quand le bloc est étroit, des colonnes
  // d'au moins 280 px au large (trois lignes au plus).
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { currentTrack } from "$lib/stores/player/player.store";
  import { recent } from "$lib/stores/recent/recent.store";
  import { playInAlbum } from "$lib/actions/player/PlayerAction";
  import { groupByAlbum } from "$lib/utils/groupByAlbum";
  import { gridColumns } from "$lib/utils/grid";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import { fit, tier } from "$lib/config/homeLayout";

  // Le hero montre déjà le morceau chargé (ou le dernier écouté) : on part du suivant.
  const cheminCourant = $derived($currentTrack.path);
  const historique = $derived.by(() => {
    const exclu = cheminCourant ?? $recent[0]?.path;
    return $recent.filter((r) => r.path !== exclu);
  });
  const albums = $derived(groupByAlbum(historique));

  let largeur = $state(0);
  const palier = $derived(tier(largeur || 1200));
  const colonnes = $derived(palier === 0 ? 1 : fit(largeur, 280, 24));
  const total = $derived(
    palier === 0 ? 5 : Math.min(colonnes * 3, albums.length < colonnes ? colonnes : Math.floor(albums.length / colonnes) * colonnes),
  );

  let occupe = $state<string | null>(null);

  /** Joue dans son album quand il est en bibliothèque, sinon dans l'historique. */
  async function play(cle: string, path: string) {
    if (occupe) return;
    occupe = cle;
    try {
      await playInAlbum(path, { fromStart: false, fallback: historique.map((r) => r.path) });
    } finally {
      occupe = null;
    }
  }

  const trackCount = (n: number) => (n === 1 ? $t("home.track_one") : $t("home.tracks_n", { n }));
</script>

{#if albums.length > 0}
<section id="recemment-joues" bind:clientWidth={largeur} class="scroll-mt-6 flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="min-w-0 truncate text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.recently_played")}</h2>
    <div class="shrink-0 flex items-center gap-5">
      {#if palier >= 1}
        <button type="button" onclick={() => recent.clear()}
                class="text-sm text-neutral-500 dark:text-[#9aa39e] hover:text-neutral-800 dark:hover:text-neutral-200 cursor-pointer transition-colors">
          {$t("home.clear_history")}
        </button>
      {/if}
      <button type="button" onclick={() => goto("/playlist/recent")}
              class="text-sm font-semibold text-emerald-600 dark:text-accent-500 hover:underline cursor-pointer">
        {$t("home.see_all")}
      </button>
    </div>
  </div>

  <ul class="grid gap-x-6 gap-y-0.5" style:grid-template-columns={gridColumns(colonnes)} aria-label={$t("home.recents_aria")}>
    {#each albums.slice(0, total) as a (a.cle)}
      <li class="min-w-0">
      <button type="button" onclick={() => play(a.cle, a.pistes[0].path)}
              title={$t("home.resume_album")} aria-label="{$t('home.resume_album')} : {a.album}"
              class="group w-full min-w-0 grid grid-cols-[48px_minmax(0,1fr)_auto] items-center gap-3 p-1.5 rounded-xl text-left cursor-pointer transition-colors
                     hover:bg-black/[0.04] dark:hover:bg-white/[0.06]">
        <span class="relative w-12 h-12 rounded-lg overflow-hidden bg-neutral-200 dark:bg-neutral-800 flex items-center justify-center">
          {#if a.pochette}
            <CoverImg path={a.pochette} alt="" size="thumb" class="w-full h-full object-cover" />
          {:else}
            <Icon icon="lucide:disc-3" width={20} class="text-neutral-400" />
          {/if}
          <span class="absolute inset-0 flex items-center justify-center bg-black/50 text-white transition-opacity duration-150
                       {occupe === a.cle ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'}">
            <Icon icon={occupe === a.cle ? "lucide:loader-circle" : "mynaui:play-solid"} width={16} class={occupe === a.cle ? "animate-spin" : ""} />
          </span>
        </span>
        <span class="min-w-0 flex flex-col gap-0.5">
          <span class="text-[14px] font-semibold truncate text-neutral-900 dark:text-white">{a.album}</span>
          <span class="text-[12.5px] truncate text-neutral-500 dark:text-[#9aa39e]">{a.artiste ?? ""}</span>
        </span>
        <span class="text-[12px] whitespace-nowrap text-neutral-500 dark:text-[#9aa39e]">{trackCount(a.pistes.length)}</span>
      </button>
      </li>
    {/each}
  </ul>
</section>
{/if}
