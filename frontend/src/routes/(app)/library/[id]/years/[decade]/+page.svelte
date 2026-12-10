<script lang="ts">
// Page d'une période (0.4) : une décennie, ou l'une de ses années (`?annee=`). Albums,
// morceaux ou artistes (`?vue=`). Les filtres venus de la page Années (genres, qualité,
// formats…) resserrent tout, chiffres compris, et se retirent en pastilles.
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { untrack } from "svelte";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { selectionStore } from "$lib/stores/library/selection.store";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import { resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import { listenDuration } from "$lib/utils/date";
import { sortKey, comparerNaturel } from "$lib/utils/sortKey";
import { shortDecade, decadeHue } from "$lib/utils/period";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import YearChips from "$lib/components/ui/input/YearChips.svelte";
import CollectionBrowser, { type TriAlbums } from "$lib/components/library/common/CollectionBrowser.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import type { ArtistListRow as Artist } from "$lib/types/response/library";
import InheritedFilters from "$lib/components/library/filters/InheritedFilters.svelte";
import { albumMatches, countFilters, listPills, readListFilters, trackMatches, writeListFilters, type ListFilters } from "$lib/utils/listFilters";

let { data } = $props();

const libraryId = $derived(data.library.id);
const decennie = $derived(data.decennie);
const annee = $derived(data.annee);
// ─── Filtres reçus (la période elle-même vient du chemin et de `?annee=`) ───
const herites = $derived({ ...readListFilters(page.url.searchParams), decades: [], year: null, min: 1 } as ListFilters);
const resserre = $derived(countFilters(herites) > 0);
const albumParId = $derived(new Map(data.allAlbums.map((a) => [a.id, a])));
const tracks = $derived(
  resserre ? data.tracks.filter((x) => trackMatches(x, herites, x.album_id ? albumParId.get(x.album_id) : undefined)) : data.tracks,
);
function changerHerites(f: ListFilters) {
  const url = new URL(page.url.href);
  writeListFilters(url.searchParams, { ...f, decades: [], year: null }, true);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}
const pastillesHeritees = $derived(listPills(herites, changerHerites, $t, (d) => String(d)));
const retour = $derived.by(() => {
  const q = writeListFilters(new URLSearchParams(), herites).toString();
  return `/library/${libraryId}/years${q ? `?${q}` : ""}`;
});
// La vue vit dans l'adresse : elle se partage et survit au retour.
type Vue = "albums" | "morceaux" | "artistes";
const vue = $derived.by((): Vue => {
  const v = page.url.searchParams.get("vue");
  return v === "morceaux" || v === "artistes" ? v : "albums";
});
const debut = $derived(annee ?? decennie);
const fin = $derived(annee ?? decennie + 9);

function setParam(cle: string, valeur: string | null) {
  const url = new URL(page.url.href);
  if (valeur) url.searchParams.set(cle, valeur);
  else url.searchParams.delete(cle);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

// Une autre période : la sélection portait sur l'ancienne, le cache des tags aussi.
$effect(() => {
  void debut;
  void fin;
  untrack(() => selectionStore.stop());
});
$effect(() => {
  void tracks;
  resetTagCache();
});

// ─── Albums ───
const byTitle = (x: string, y: string) => comparerNaturel.compare(sortKey(x), sortKey(y));
const albumsDecennie = $derived(
  data.allAlbums.filter((a) => a.year != null && a.year >= decennie && a.year <= decennie + 9 && (!resserre || albumMatches(a, herites))),
);
const parAnnee = $derived.by(() => {
  const m = new Map<number, number>();
  for (const a of albumsDecennie) m.set(a.year!, (m.get(a.year!) ?? 0) + 1);
  return m;
});

let triAlbums = $state<TriAlbums>("year");
const albums = $derived(
  albumsDecennie
    .filter((a) => a.year! >= debut && a.year! <= fin)
    .sort((x, y) =>
      triAlbums === "title" ? byTitle(x.title, y.title)
      : triAlbums === "artist" ? byTitle(x.artist ?? "", y.artist ?? "") || (y.year! - x.year!)
      : (y.year! - x.year!) || byTitle(x.artist ?? "", y.artist ?? "") || byTitle(x.title, y.title)),
);

// ─── Artistes : les plus présents sur la période ───
const artistes = $derived.by((): Artist[] => {
  const n = new Map<string, number>();
  for (const x of tracks) if (x.artist_id) n.set(x.artist_id, (n.get(x.artist_id) ?? 0) + 1);
  const parId = new Map(data.allArtists.map((a) => [a.id, a]));
  return [...n.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([id]) => parId.get(id))
    .filter((a): a is Artist => !!a);
});

// ─── Chiffres et teinte ───
const h = $derived(decadeHue(decennie));
const titre = $derived(annee != null ? String(annee) : $t("home.decade_name", { d: shortDecade(decennie) }));
// L'en-tête ne suit pas le tri choisi : les plus récents de la période.
const pochettes = $derived(
  albumsDecennie
    .filter((a) => a.year! >= debut && a.year! <= fin)
    .sort((x, y) => y.year! - x.year!)
    .map((a) => a.cover_url)
    .filter((c): c is string => !!c)
    .slice(0, 4),
);
const plural = (n: number, un: string, n_: string) => $t(n === 1 ? un : n_);
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0));

// ─── Morceaux ───
let tri = $state<string>("year");
let sens = $state<SortDir>("desc");
const tries = $derived(sortTracks(tracks, tri, sens));
</script>

<!-- Quatre pochettes de la période, sinon des dégradés dans sa teinte avec son nombre. -->
{#snippet mosaique(taille: string, petit: boolean)}
  <div class="relative {taille} shrink-0 rounded-[14px] overflow-hidden grid grid-cols-2 grid-rows-2 gap-0.5 isolate bg-(--rg-bg)
              shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
    {#each [0, 1, 2, 3] as k (k)}
      {#if pochettes[k]}
        <CoverImg path={pochettes[k]} alt="" class="w-full h-full" />
      {:else}
        <span style="background: linear-gradient({135 + k * 40}deg, oklch({0.55 - k * 0.06} 0.1 {(h + k * 23) % 360}), oklch(0.2 0.04 {(h + k * 23) % 360}))"></span>
      {/if}
    {/each}
    {#if !petit}
      <span class="absolute inset-0 bg-linear-to-t from-black/70 via-black/10 to-transparent pointer-events-none"></span>
      <span class="absolute left-4 bottom-3 text-white font-extrabold leading-none tracking-[-0.03em] text-[44px] @max-[760px]:text-[32px]">
        {annee ?? shortDecade(decennie)}
      </span>
    {/if}
    <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
  </div>
{/snippet}

{#if data.erreur}
  <PageState icon="material-symbols:calendar-month-outline-rounded" message={$t("period_view.error")} lien={{ href: retour, label: $t("period_view.back") }} />

{:else}
<DetailPage image={pochettes[0] ?? null} retourHref={retour} retourLabel={$t("period_view.back")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(tries, false, libraryId)}>
  {#snippet mini()}
    {@render mosaique("w-8.5 h-8.5 rounded-[7px]!", true)}
    <b class="truncate text-[15px] text-(--rg-tx)">{titre}</b>
  {/snippet}
  {#snippet barre()}<SelectionToggle /><ViewModeSwitch class="bg-(--rg-carte)/80" />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-6" style="--gc: oklch(0.7 0.17 {h})">
      {@render mosaique("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", false)}

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          <span class="w-5 h-0.75 rounded-full bg-(--gc)"></span>{$t(annee != null ? "period_view.kicker_year" : "period_view.kicker_decade")}
        </div>
        <h1 class="font-extrabold leading-none tracking-[-0.03em] text-(--rg-tx) text-[72px] @max-[760px]:text-[44px]">{titre}</h1>

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(albums.length)}</b> {plural(albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
          <span class="text-(--rg-mu2)">·</span>
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(tracks.length)}</b> {plural(tracks.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
          {#if artistes.length}
            <span class="text-(--rg-mu2)">·</span>
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(artistes.length)}</b> {plural(artistes.length, "library_head.artists_one", "library_head.artists_n")}</span>
          {/if}
          {#if duree}
            <span class="text-(--rg-mu2)">·</span>
            <span>{listenDuration(duree, $t)}</span>
          {/if}
        </div>

        <InheritedFilters pills={pastillesHeritees} wholeLabel={$t("period_view.whole_period")}
                          onwhole={() => changerHerites(readListFilters(new URLSearchParams()))} />

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("artist_view.play_all")} disabled={!tracks.length} onclick={() => handleTracksPlay(tries, false, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
        </div>
      </div>
    </div>

    <div class="pb-6">
      <YearChips {decennie} {annee} total={albumsDecennie.length} label={$t("home.decade_name", { d: shortDecade(decennie) })}
                 compte={(y) => parAnnee.get(y) ?? 0} onchoisir={(y) => setParam("annee", y == null ? null : String(y))} />
    </div>

    <!-- ─── Albums, morceaux ou artistes ─── -->
    <CollectionBrowser {libraryId} {vue} onvue={(v) => setParam("vue", v === "albums" ? null : v)} cle={String(debut)} filtres={["genre", "qualite"]}
                       vues={[
                         { value: "albums", label: $t("library.albums"), icon: "material-symbols:album-outline-rounded", count: albums.length },
                         { value: "morceaux", label: $t("library.tracks"), icon: "material-symbols:music-note-rounded", count: tracks.length },
                         { value: "artistes", label: $t("library.artists"), icon: "material-symbols:person-outline-rounded", count: artistes.length },
                       ]}
                       {albums} bind:triAlbums {artistes} artistesDesc={$t("period_view.artists_desc")}
                       tracks={tries} bind:tri bind:sens triDescendant={["year", "created_at"]} vide={$t("period_view.empty")}
                       sousTitre={(track) => [track.artist, track.album, track.year?.slice(0, 4)].filter(Boolean).join(" · ")}
                       tris={[
                         { value: "year", label: $t("artist_view.sort_year") },
                         { value: "title", label: $t("artist_view.sort_title") },
                         { value: "artist", label: $t("genre_view.sort_artist") },
                         { value: "created_at", label: $t("genre_view.sort_added") },
                       ]} />
</DetailPage>
{/if}
