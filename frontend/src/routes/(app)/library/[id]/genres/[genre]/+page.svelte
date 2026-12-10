<script lang="ts">
// Page d'un genre (0.4) : mosaïque et chiffres, puis ses albums, ses morceaux ou ses
// artistes (`?vue=`), comme une période. Les filtres de titres venus de la page Genres
// (`?decades=&tiers=&formats=`) resserrent tout, chiffres compris, et se retirent en pastilles.
import { page } from "$app/state";
import { goto } from "$app/navigation";
import Icon from "@iconify/svelte";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import { resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import { listenDuration } from "$lib/utils/date";
import { hue } from "$lib/utils/text";
import { genreIcon } from "$lib/utils/genreIcon";
import { sortKey, comparerNaturel } from "$lib/utils/sortKey";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import ChipLink from "$lib/components/ui/link/ChipLink.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import CollectionContextMenu from "$lib/components/ui/contextmenu/CollectionContextMenu.svelte";
import InheritedFilters from "$lib/components/library/filters/InheritedFilters.svelte";
import CollectionBrowser, { type TriAlbums } from "$lib/components/library/common/CollectionBrowser.svelte";
import type { ArtistListRow as Artist } from "$lib/types/response/library";
import { shortDecade } from "$lib/utils/period";
import { BEFORE, FIRST_DECADE, narrowsTracks, readFilters, trackKept, writeFilters, type GenreFilters } from "$lib/utils/genreFilter";

let { data } = $props();

const libraryId = $derived(data.library.id);
const genre = $derived(data.genre);
// ─── Filtres venus de la page Genres ───
const venus = $derived(readFilters(page.url.searchParams));
const resserre = $derived(narrowsTracks(venus));
const anneeAlbum = $derived(new Map(data.allAlbums.map((a) => [a.id, a.year])));
const tracks = $derived(
  resserre ? data.tracks.filter((x) => trackKept(x, venus, x.album_id ? anneeAlbum.get(x.album_id) : null)) : data.tracks,
);
const albumsGardes = $derived(new Set(tracks.map((x) => x.album_id)));
function changerVenus(f: GenreFilters) {
  const url = new URL(page.url.href);
  writeFilters(url.searchParams, f);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}
const pastillesVenues = $derived([
  ...venus.decades.map((d) => ({
    cle: `d${d}`,
    label: d === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : $t("home.decade_name", { d: shortDecade(d) }),
    sans: { ...venus, decades: venus.decades.filter((x) => x !== d) },
  })),
  ...venus.tiers.map((q) => ({ cle: q, label: $t(`quality_view.tier_${q}`), sans: { ...venus, tiers: venus.tiers.filter((x) => x !== q) } })),
  ...venus.formats.map((f) => ({ cle: `f${f}`, label: f, sans: { ...venus, formats: venus.formats.filter((x) => x !== f) } })),
]);
// Retour à la liste avec les mêmes filtres (taille comprise, transmise par le lien).
const retour = $derived.by(() => {
  const q = writeFilters(new URLSearchParams(), venus).toString();
  return `/library/${libraryId}/genres${q ? `?${q}` : ""}`;
});

let defilement = $state<HTMLDivElement | null>(null);

// Un autre genre : le cache des tags et le défilement repartent de zéro.
$effect(() => {
  void tracks;
  resetTagCache();
  defilement?.scrollTo({ top: 0 });
});

// ─── Albums et artistes du genre ───
const byTitle = (x: string, y: string) => comparerNaturel.compare(sortKey(x), sortKey(y));
const albums = $derived(
  data.allAlbums
    .filter((a) => a.genre?.toLowerCase() === genre.toLowerCase() && (!resserre || albumsGardes.has(a.id)))
    .sort((x, y) => (y.year ?? 0) - (x.year ?? 0) || byTitle(x.title, y.title)),
);
// La vue vit dans l'adresse : elle se partage et survit au retour. Sans album, on montre les morceaux.
type Vue = "albums" | "morceaux" | "artistes";
const vue = $derived.by((): Vue => {
  const v = page.url.searchParams.get("vue");
  return v === "morceaux" || v === "artistes" || v === "albums" ? v : albums.length ? "albums" : "morceaux";
});
function setVue(v: string) {
  const url = new URL(page.url.href);
  url.searchParams.set("vue", v);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

let triAlbums = $state<TriAlbums>("year");
const albumsTries = $derived(
  [...albums].sort((x, y) =>
    triAlbums === "title" ? byTitle(x.title, y.title)
    : triAlbums === "artist" ? byTitle(x.artist ?? "", y.artist ?? "") || (y.year ?? 0) - (x.year ?? 0)
    : (y.year ?? 0) - (x.year ?? 0) || byTitle(x.title, y.title)),
);

// Les plus présents d'abord : le nombre de titres du genre, pas de toute leur carrière.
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
const h = $derived(hue(genre));
const couleur = $derived(`oklch(0.7 0.17 ${h})`);
const pochettes = $derived(albums.map((a) => a.cover_url).filter((c): c is string => !!c).slice(0, 4));
const plural = (n: number, un: string, n_: string) => $t(n === 1 ? un : n_);
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0));
const periode = $derived.by(() => {
  const ans = albums.map((a) => a.year ?? 0).filter((y) => y > 0);
  if (!ans.length) return null;
  const [min, max] = [Math.min(...ans), Math.max(...ans)];
  return min === max ? String(min) : `${min} – ${max}`;
});

// ─── Tous les titres ───
let tri = $state<string>("title");
let sens = $state<SortDir>("asc");
const tries = $derived(sortTracks(tracks, tri, sens));
let menu = $state<{ x: number; y: number } | null>(null);
</script>

<!-- Mosaïque du genre : quatre pochettes, sinon des dégradés dans sa teinte. -->
{#snippet mosaique(taille: string, icone: number)}
  <div class="relative {taille} shrink-0 rounded-[14px] overflow-hidden grid grid-cols-2 grid-rows-2 gap-0.5 isolate bg-(--rg-bg)
              shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
    {#each [0, 1, 2, 3] as k (k)}
      {#if pochettes[k]}
        <CoverImg path={pochettes[k]} alt="" class="w-full h-full" />
      {:else}
        <span style="background: linear-gradient({135 + k * 40}deg, oklch({0.55 - k * 0.06} 0.1 {(h + k * 23) % 360}), oklch(0.2 0.04 {(h + k * 23) % 360}))"></span>
      {/if}
    {/each}
    {#if pochettes.length === 0}
      <span class="absolute inset-0 flex items-center justify-center text-white/85"><Icon icon={genreIcon(genre)} width={icone} /></span>
    {/if}
    <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
  </div>
{/snippet}

{#if data.erreur}
  <PageState icon="material-symbols:sell-outline-rounded" message={$t("genre_view.error")} lien={{ href: retour, label: $t("genre_view.back") }} />

{:else}
<DetailPage bind:defilement image={pochettes[0] ?? null} retourHref={retour} retourLabel={$t("genre_view.back")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(tries, false, libraryId)}>
  {#snippet mini()}
    {@render mosaique("w-8.5 h-8.5 rounded-[7px]!", 16)}
    <b class="truncate text-[15px] text-(--rg-tx)">{genre}</b>
  {/snippet}
  {#snippet barre()}<SelectionToggle /><ViewModeSwitch class="bg-(--rg-carte)/80" />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7" style="--gc: {couleur}">
      {@render mosaique("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", 64)}

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          <span class="w-5 h-0.75 rounded-full bg-(--gc)"></span>{$t("genre_view.kicker")}
        </div>
        <h1 class="font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                   {genre.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" title={genre}>{genre}</h1>

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          {#if albums.length}
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(albums.length)}</b> {plural(albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
            <span class="text-(--rg-mu2)">·</span>
          {/if}
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(tracks.length)}</b> {plural(tracks.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
          {#if artistes.length}
            <span class="text-(--rg-mu2)">·</span>
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(artistes.length)}</b> {plural(artistes.length, "library_head.artists_one", "library_head.artists_n")}</span>
          {/if}
          {#if duree}
            <span class="text-(--rg-mu2)">·</span>
            <span>{listenDuration(duree, $t)}</span>
          {/if}
          {#if periode}
            <span class="text-(--rg-mu2)">·</span>
            <span>{periode}</span>
          {/if}
        </div>

        <InheritedFilters pills={pastillesVenues.map((p) => ({ cle: p.cle, label: p.label, retirer: () => changerVenus(p.sans) }))}
                          wholeLabel={$t("genre_view.whole_genre")} onwhole={() => changerVenus({ ...venus, decades: [], tiers: [], formats: [] })} />

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("artist_view.play_all")} disabled={!tracks.length} onclick={() => handleTracksPlay(tries, false, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
          <RoundButton icon="material-symbols:more-horiz" title={$t("album_view.more")}
                       onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); menu = { x: r.left, y: r.bottom + 6 }; }} />
          {#if artistes.length}
            <div class="flex flex-wrap gap-1.5 ml-1.5 @max-[760px]:ml-0">
              {#each artistes.slice(0, 3) as a (a.id)}<ChipLink href={`/library/${libraryId}/artists/${a.id}`} label={a.name} title={$t("genre_view.artist_title")} />{/each}
            </div>
          {/if}
        </div>
      </div>
    </div>

    <!-- ─── Albums, morceaux ou artistes ─── -->
    <CollectionBrowser {libraryId} {vue} onvue={setVue} cle={genre} filtres={["annee", "qualite"]}
                       vues={[
                         { value: "albums", label: $t("library.albums"), icon: "material-symbols:album-outline-rounded", count: albums.length },
                         { value: "morceaux", label: $t("library.tracks"), icon: "material-symbols:music-note-rounded", count: tracks.length },
                         { value: "artistes", label: $t("library.artists"), icon: "material-symbols:person-outline-rounded", count: artistes.length },
                       ]}
                       albums={albumsTries} bind:triAlbums {artistes} artistesDesc={$t("genre_view.artists_desc")}
                       tracks={tries} bind:tri bind:sens triDescendant={["year", "created_at"]} sansColonne="genre" vide={$t("genre_view.empty")}
                       tris={[
                         { value: "title", label: $t("artist_view.sort_title") },
                         { value: "artist", label: $t("genre_view.sort_artist") },
                         { value: "year", label: $t("artist_view.sort_year") },
                         { value: "created_at", label: $t("genre_view.sort_added") },
                       ]} />
</DetailPage>

{#if menu}
  <CollectionContextMenu title={genre} type="genre" loadTracks={async () => tries} x={menu.x} y={menu.y} onclose={() => (menu = null)} {libraryId} />
{/if}
{/if}
