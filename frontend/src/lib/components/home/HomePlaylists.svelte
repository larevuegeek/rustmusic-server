<script lang="ts">
  // Vos playlists sur l'accueil : les épinglées d'abord, puis les plus récentes.
  import { page } from "$app/state";
  import { t, lang } from "$lib/i18n/i18n";
  import { goto } from "$app/navigation";
  import { gridColumns } from "$lib/utils/grid";
  import { fit, tier } from "$lib/config/homeLayout";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { isButtonShown } from "$lib/config/shownButtons";
  import HomeRow from "./HomeRow.svelte";
  import PlaylistCard from "$lib/components/playlist/PlaylistCard.svelte";
  import type { Playlist } from "$lib/types/response/playlist";
  import { playlistTracks } from "$lib/actions/playlist/PlaylistAction";
  import { handleTracksPlay } from "$lib/actions/library/PlayAction";

  async function lire(p: Playlist) {
    handleTracksPlay(await playlistTracks(p.id));
  }

  // `couvertures` : GET /api/libraries/sidebar/covers, par clé `playlist:<id>`.
  let { couvertures }: { couvertures: Record<string, string[]> } = $props();

  // D'après la largeur du bloc (RustMusic 0.5.3) : étroit, 4 lignes compactes ; moyen,
  // 3 colonnes sur deux lignes ; large, une ligne de cartes d'au moins 150 px.
  let largeur = $state(0);
  const palier = $derived(tier(largeur || 1200));
  // Apparence › Boutons affichés › Accueil : sous-titres des sections.
  const sousTitres = $derived(isButtonShown($settingsStore, "home_subtitles"));
  const colonnes = $derived(palier === 1 ? 3 : fit(largeur, 150, 18));
  // Le serveur ne date pas ses playlists : l'identifiant, croissant, en tient lieu.
  const affichees = $derived(
    ((page.data.playlists ?? []) as Playlist[]).filter((p) => !p.is_mix)
      .sort((x, y) => Number(y.pinned) - Number(x.pinned) || y.id - x.id)
      .slice(0, palier === 0 ? 4 : palier === 1 ? 6 : colonnes),
  );

  function subtitle(p: Playlist) {
    const genre = p.is_smart ? $t("sidebar.playlist_auto") : $t("sidebar.playlist");
    if (p.track_count === 0) return p.is_smart ? genre : `${genre} · ${$t("sidebar.empty")}`;
    const n = p.track_count;
    return `${genre} · ${n === 1 ? $t("home.track_one") : $t("home.tracks_n", { n: n.toLocaleString($lang) })}`;
  }
</script>

{#if affichees.length > 0}
<section bind:clientWidth={largeur} class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="min-w-0 truncate text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("playlists_view.home_title")}</h2>
    {#if palier >= 2 && sousTitres}
      <span class="flex-1 min-w-0 truncate text-sm text-neutral-500 dark:text-[#9aa39e]">{$t("playlists_view.home_desc")}</span>
    {/if}
    <a href="/playlists" class="shrink-0 text-sm font-semibold text-emerald-600 dark:text-emerald-400 hover:underline">{$t("playlists_view.all")}</a>
  </div>
  {#if palier === 0}
    <div class="flex flex-col gap-0.5">
      {#each affichees as p (p.id)}
        <HomeRow cover={couvertures[`playlist:${p.id}`]?.[0] ?? null} title={p.name} detail={subtitle(p)}
                 icon={p.icon ?? "material-symbols:queue-music-rounded"} onclick={() => goto(`/playlist/${p.id}`)} />
      {/each}
    </div>
  {:else}
    <div class="grid gap-[18px]" style:grid-template-columns={gridColumns(colonnes)}>
      {#each affichees as p (p.id)}
        <PlaylistCard href={`/playlist/${p.id}`} nom={p.name} sousTitre={subtitle(p)} couleur={p.color} icone={p.icon}
                      auto={p.is_smart} couvertures={couvertures[`playlist:${p.id}`] ?? []} onlire={() => lire(p)} />
      {/each}
    </div>
  {/if}
</section>
{/if}
