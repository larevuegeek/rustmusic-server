<script lang="ts">
// Fiche d'un niveau de qualité (ou d'un de ses groupes : 24/96, DSD64, MP3 320…), comme
// celle d'un genre : mosaïque et chiffres, ce que contient le niveau (groupes, formats,
// genres, époques), puis ses albums, ses morceaux ou ses artistes (`?vue=`).
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { untrack } from "svelte";
import { t, tc } from "$lib/i18n/i18n";
import { formatNumber, formatSize } from "$lib/utils/format";
import { listenDuration } from "$lib/utils/date";
import { sortKey, comparerNaturel } from "$lib/utils/sortKey";
import { tierAccent } from "$lib/utils/quality";
import { genreBars, eraBars, formatBars, yearSpan } from "$lib/utils/trackBreakdown";
import { resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import { selectionStore } from "$lib/stores/library/selection.store";
import { handleTracksPlay, handleAlbumsMix } from "$lib/actions/library/PlayAction";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import ChipLink from "$lib/components/ui/link/ChipLink.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import CollectionBrowser, { type TriAlbums } from "$lib/components/library/common/CollectionBrowser.svelte";
import { filterAlbums, filterTracks, readPageFilters, writePageFilters } from "$lib/utils/pageFilters";
import BarsCard, { type Barre } from "$lib/components/library/common/BarsCard.svelte";
import type { ArtistListRow as Artist } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const niveau = $derived(data.niveau);
// Filtres dans l'adresse (pas la qualité : c'est la page) ; ils resserrent tout, chiffres compris.
const filtres = $derived(readPageFilters(page.url.searchParams, ["quality"]));
const albumParId = $derived(new Map(data.albums.map((a) => [a.id, a])));
const tracks = $derived(filterTracks(data.tracks, filtres, albumParId));
const albumsF = $derived(filterAlbums(data.albums, filtres));
const k = $derived(data.tierKey ?? "unknown");

let defilement = $state<HTMLDivElement | null>(null);
// Un autre niveau ou groupe : la sélection, le cache des tags et le défilement repartent de zéro.
$effect(() => {
  void data.tracks;
  untrack(() => {
    selectionStore.stop();
    resetTagCache();
    defilement?.scrollTo({ top: 0 });
  });
});

const nomNiveau = $derived($t(`quality_view.tier_${k}`));
const titre = $derived(data.groupe ?? nomNiveau);
const surTitre = $derived(data.groupe == null
  ? $t("quality_view.kicker_tier")
  : $t(k === "dsd" ? "quality_view.kicker_rate" : k === "hires" ? "quality_view.kicker_resolution" : "quality_view.kicker_format"));
const lienNiveau = $derived(`/library/${libraryId}/quality/${k}`);

// ─── Albums et artistes ───
const byTitle = (x: string, y: string) => comparerNaturel.compare(sortKey(x), sortKey(y));
let triAlbums = $state<TriAlbums>("year");
const albumsTries = $derived(
  [...albumsF].sort((x, y) =>
    triAlbums === "title" ? byTitle(x.title, y.title)
    : triAlbums === "artist" ? byTitle(x.artist ?? "", y.artist ?? "") || (y.year ?? 0) - (x.year ?? 0)
    : (y.year ?? 0) - (x.year ?? 0) || byTitle(x.title, y.title)),
);
const artistes = $derived.by((): Artist[] => {
  const n = new Map<string, number>();
  for (const x of tracks) if (x.artist_id) n.set(x.artist_id, (n.get(x.artist_id) ?? 0) + 1);
  const parId = new Map(data.allArtists.map((a) => [a.id, a]));
  return [...n.entries()].sort((a, b) => b[1] - a[1]).map(([id]) => parId.get(id)).filter((a): a is Artist => !!a);
});

const vue = $derived.by(() => {
  const v = page.url.searchParams.get("vue");
  return v === "morceaux" || v === "artistes" || v === "albums" ? v : "albums";
});
function setVue(v: string) {
  const url = new URL(page.url.href);
  url.searchParams.set("vue", v);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

let tri = $state<string>("title");
let sens = $state<SortDir>("asc");
const tries = $derived(sortTracks(tracks, tri, sens));

// ─── Chiffres ───
const plural = (n: number, un: string, n_: string) => $tc(n, un, n_);
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0));
const taille = $derived(tracks.reduce((s, x) => s + (x.size ?? 0), 0));
const periode = $derived(yearSpan(tracks));
const pochettes = $derived(albumsF.map((a) => a.cover_url).filter((c): c is string => !!c).slice(0, 4));
const accent = $derived(niveau ? tierAccent(niveau.tier) : "var(--rg-mu)");

// ─── Dans ce niveau ───
const groupes = $derived.by((): Barre[] =>
  data.groupe != null || !niveau || niveau.groups.length < 2
    ? []
    : niveau.groups.map((g) => ({
        cle: g.label, label: g.label, n: g.albums.length, couleur: accent,
        href: `${lienNiveau}?group=${encodeURIComponent(g.label)}`,
      })));
const formats = $derived(formatBars(tracks, $t("quality_view.no_format")));
const genres = $derived(genreBars(tracks, libraryId));
const epoques = $derived(eraBars(tracks, libraryId, $t, $t("quality_view.undated")));
</script>

<!-- Mosaïque du niveau : quatre pochettes, le badge du niveau par-dessus. -->
{#snippet mosaique(taille: string, badge: boolean)}
  <div class="relative {taille} shrink-0 rounded-[14px] overflow-hidden isolate bg-(--rg-bg)
              shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]"
       style="--h: {niveau?.tier.hue ?? 230}; --c: {niveau?.tier.chroma ?? 0.15}">
    {#if pochettes.length >= 4}
      <div class="absolute inset-0 grid grid-cols-2 grid-rows-2 gap-0.5">
        {#each pochettes as p (p)}<CoverImg path={p} alt="" class="w-full h-full object-cover" />{/each}
      </div>
    {:else if pochettes.length > 0}
      <CoverImg path={pochettes[0]} alt="" class="absolute inset-0 w-full h-full object-cover" />
    {:else}
      <div class="absolute inset-0 bg-[oklch(0.93_calc(0.04*var(--c))_var(--h))] dark:bg-[oklch(0.3_calc(0.08*var(--c))_var(--h))]"></div>
    {/if}
    {#if badge && niveau}
      <span class="absolute left-3 bottom-3 h-9 px-3 inline-flex items-center rounded-xl text-base font-extrabold tracking-tight
                   bg-[oklch(0.93_calc(0.04*var(--c))_var(--h))] text-[oklch(0.55_calc(0.16*var(--c))_var(--h))]
                   dark:bg-[oklch(0.3_calc(0.08*var(--c))_var(--h))] dark:text-[oklch(0.8_calc(0.14*var(--c))_var(--h))]
                   shadow-[0_6px_18px_rgba(0,0,0,0.25)]">{niveau.tier.badge}</span>
    {/if}
    <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
  </div>
{/snippet}

{#if data.erreur || !niveau}
  <PageState icon="material-symbols:high-quality-outline-rounded" message={$t("quality_view.page_error")} lien={{ href: `/library/${libraryId}/quality`, label: $t("library.quality") }} />

{:else}
<DetailPage bind:defilement image={pochettes[0] ?? null} retourHref={`/library/${libraryId}/quality`} retourLabel={$t("library.quality")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(tries, false, libraryId)}>
  {#snippet mini()}
    {@render mosaique("w-8.5 h-8.5 rounded-[7px]!", false)}
    <b class="truncate text-[15px] text-(--rg-tx)">{titre}</b>
  {/snippet}
  {#snippet barre()}<ViewModeSwitch class="bg-(--rg-carte)/80" /><SelectionToggle />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7" style="--gc: {accent}">
      {@render mosaique("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", true)}

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          <span class="w-5 h-0.75 rounded-full bg-(--gc)"></span>{surTitre}
        </div>
        <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                   {titre.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" title={titre}>{titre}</h1>
        <p class="text-[15px] text-(--rg-tx2)">{$t(`quality_view.rule_${k}`)}</p>

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(data.albums.length)}</b> {plural(data.albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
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
          {#if taille}
            <span class="text-(--rg-mu2)">·</span>
            <span>{formatSize(taille)}</span>
          {/if}
          {#if periode}
            <span class="text-(--rg-mu2)">·</span>
            <span>{periode}</span>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("artist_view.play_all")} disabled={!tracks.length} onclick={() => handleTracksPlay(tries, false, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
          <RoundButton icon="material-symbols:auto-awesome-motion-outline-rounded" title={$t("quality_view.mix", { name: titre })} disabled={!data.albums.length}
                       onclick={() => handleAlbumsMix(libraryId, data.albums.map((a) => a.id), data.sounds)} />
          <div class="flex flex-wrap gap-1.5 ml-1.5 @max-[760px]:ml-0">
            {#if data.groupe != null}
              <ChipLink href={lienNiveau} label={$t("quality_view.in_tier", { name: nomNiveau })} title={nomNiveau} />
            {/if}
            {#each artistes.slice(0, data.groupe != null ? 2 : 3) as a (a.id)}<ChipLink href={`/library/${libraryId}/artists/${a.id}`} label={a.name} title={$t("genre_view.artist_title")} />{/each}
          </div>
        </div>
      </div>
    </div>

    <!-- ─── Dans ce niveau ─── -->
    {#if tracks.length}
      <div class="pb-8">
        <h2 class="text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx) mb-4">{$t("quality_view.composition")}</h2>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(260px,1fr))] gap-4">
          {#if groupes.length}<BarsCard titre={$t("quality_view.groups")} icone="material-symbols:category-outline-rounded" barres={groupes} total={data.albums.length} />{/if}
          {#if formats.length}<BarsCard titre={$t("quality_view.formats")} icone="material-symbols:audio-file-outline-rounded" barres={formats} total={tracks.length} />{/if}
          {#if genres.length}<BarsCard titre={$t("library.genres")} icone="material-symbols:sell-outline-rounded" barres={genres} total={tracks.length} />{/if}
          {#if epoques.length}<BarsCard titre={$t("quality_view.eras")} icone="material-symbols:calendar-month-outline-rounded" barres={epoques} total={tracks.length} />{/if}
        </div>
      </div>
    {/if}

    <!-- ─── Albums, morceaux ou artistes ─── -->
    <CollectionBrowser {libraryId} {vue} onvue={setVue} cle={`${k}|${data.groupe ?? ""}`}
                       filtres={{ value: filtres, onchange: (f) => writePageFilters(f, ["min", "group"]), axis: ["quality"], albums: data.albums, tracks: data.tracks, albumById: albumParId }}
                       vues={[
                         { value: "albums", label: $t("library.albums"), icon: "material-symbols:album-outline-rounded", count: albumsF.length },
                         { value: "morceaux", label: $t("library.tracks"), icon: "material-symbols:music-note-rounded", count: tracks.length },
                         { value: "artistes", label: $t("library.artists"), icon: "material-symbols:person-outline-rounded", count: artistes.length },
                       ]}
                       albums={albumsTries} bind:triAlbums {artistes} artistesDesc={$t("quality_view.page_artists_desc")}
                       tracks={tries} bind:tri bind:sens triDescendant={["year", "created_at"]} vide={$t("quality_view.page_empty")}
                       tris={[
                         { value: "title", label: $t("artist_view.sort_title") },
                         { value: "artist", label: $t("genre_view.sort_artist") },
                         { value: "year", label: $t("artist_view.sort_year") },
                         { value: "created_at", label: $t("genre_view.sort_added") },
                       ]} />
</DetailPage>
{/if}
