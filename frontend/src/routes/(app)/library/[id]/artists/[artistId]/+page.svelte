<script lang="ts">
// Page d'un artiste (0.4) : portrait et chiffres, discographie, tous ses titres regroupés par album,
// « apparaît sur », puis ses voisins. Les titres arrivent par pages de 500 (« Afficher plus »).
import Icon from "@iconify/svelte";
import { untrack } from "svelte";
import { page } from "$app/state";
import { t, tc } from "#lib/i18n/i18n.ts";
import { formatNumber } from "#lib/utils/format.ts";
import { sendJson } from "#lib/api/json.ts";
import { toastFailure } from "#lib/api/notify.ts";
import { versions } from "#lib/stores/library/versions.store.ts";
import { selectionStore } from "#lib/stores/library/selection.store.ts";
import { viewMode } from "#lib/stores/library/viewMode.store.ts";
import { rowDensity } from "#lib/stores/library/rowDensity.store.ts";
import { trackPrefs } from "#lib/stores/library/trackColumns.store.ts";
import { liked } from "#lib/stores/playlist/like.store.ts";
import { settingsStore } from "#lib/stores/settings/settings.store.ts";
import { toasts } from "#lib/stores/ui/popin/toast/toast.store.ts";
import { handleTracksPlay } from "#lib/actions/library/PlayAction.ts";
import { playArtistMix } from "#lib/actions/mix/RelatedMixAction.ts";
import { shownKeys, resolveColumns, readWidths, sortTracks, sortArrow, type SortDir } from "#lib/config/trackColumns.ts";
import { listenDuration } from "#lib/utils/date.ts";
import { isDated, decadeOf, shortDecade } from "#lib/utils/period.ts";
import ContextMenuShell from "#lib/components/ui/contextmenu/ContextMenuShell.svelte";
import { bestQuality } from "#lib/utils/audioFormat.ts";
import { readLocal, writeLocal } from "#lib/utils/storage.ts";
import { sortKey, comparerNaturel, discOrder, compareYears, readSort } from "#lib/utils/sortKey.ts";
import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
import ImgZoom from "#lib/components/ui/tools/ImgZoom.svelte";
import QualityBadge from "#lib/components/ui/text/QualityBadge.svelte";
import DetailPage from "#lib/components/ui/layout/DetailPage.svelte";
import PageState from "#lib/components/ui/layout/PageState.svelte";
import PlayButton from "#lib/components/ui/button/PlayButton.svelte";
import RoundButton from "#lib/components/ui/button/RoundButton.svelte";
import ToolbarButton from "#lib/components/ui/button/ToolbarButton.svelte";
import DisplayMenu from "#lib/components/ui/menu/DisplayMenu.svelte";
import ChipLink from "#lib/components/ui/link/ChipLink.svelte";
import SegmentedControl from "#lib/components/ui/input/SegmentedControl.svelte";
import ViewModeSwitch from "#lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "#lib/components/ui/selection/SelectionToggle.svelte";
import CarouselSection from "#lib/components/ui/carousel/CarouselSection.svelte";
import LibraryItemMenu from "#lib/components/ui/contextmenu/LibraryItemMenu.svelte";
import TrackColumnsButton from "#lib/components/library/track/TrackColumnsButton.svelte";
import LibraryTrackTable from "#lib/components/library/track/LibraryTrackTable.svelte";
import AlbumTrackRow from "#lib/components/library/album/AlbumTrackRow.svelte";
import TrackColumns from "#lib/components/library/common/TrackColumns.svelte";
import AlbumListItem from "#lib/components/library/album/AlbumListItem.svelte";
import AlbumListRow from "#lib/components/library/album/AlbumListRow.svelte";
import ArtistListItem from "#lib/components/library/artist/ArtistListItem.svelte";
import ArtistListRow from "#lib/components/library/artist/ArtistListRow.svelte";
import InheritedFilters from "#lib/components/library/filters/InheritedFilters.svelte";
import { composerHref } from "#lib/stores/library/composerSplit.store.ts";
import { albumMatches, countFilters, filtersQuery, listPills, readListFilters, trackMatches, writeListFilters, NO_FILTERS, type ListFilters } from "#lib/utils/listFilters.ts";
import type { AlbumListRow as Album, ArtistListRow as Artist, ComposerView, PaginatedTracks, TrackListRow } from "#lib/types/response/library.ts";
import { replaceAddress } from "#lib/utils/address.ts";

let { data } = $props();

const libraryId = $derived(data.library.id);
const artist = $derived(data.artist);
// L'identité seule : un scan relit la fiche toutes les 5 s, sans changer d'artiste.
const artistId = $derived(data.artist?.id ?? null);
// ─── Filtres reçus de la liste des artistes (genres, décennies, qualité, formats) ───
const herites = $derived({ ...readListFilters(page.url.searchParams), min: 1, flags: [] } as ListFilters);
const resserre = $derived(countFilters(herites) > 0);
function changerHerites(f: ListFilters) {
  const url = new URL(page.url.href);
  writeListFilters(url.searchParams, f);
  replaceAddress(url);
}
const pastillesHeritees = $derived(listPills(herites, changerHerites, $t));
const retour = $derived(`/library/${libraryId}/artists${filtersQuery(herites)}`);

const tousAlbums = $derived(data.albums);
const albums = $derived(resserre ? tousAlbums.filter((a) => albumMatches(a, herites)) : tousAlbums);
const isAdmin = $derived(data.me?.user.role === "admin");

let defilement = $state<HTMLDivElement | null>(null);

// ─── Titres : la première page vient du chargement, les suivantes s'y ajoutent ───
// Les pages suivantes s'ajoutent ; un nouveau chargement repart de la première.
let charges = $derived<TrackListRow[]>(data.tracks);
// Les titres affichés, une ligne chacun : ceux que gardent les filtres reçus (l'année est celle de leur album).
const tracks = $derived($versions.shown(
  resserre ? $versions.onMain(charges).filter((x) => trackMatches(x, herites, x.album_id ? albumsParId.get(x.album_id) : undefined)) : charges,
));
let suite = $state(false);
$effect(() => {
  void [libraryId, artistId];
  untrack(openFirst);
});
// Aussi compositeur : lien vers sa page, cherché à part pour ne pas retarder celle-ci (#104).
let compositeur = $state<ComposerView | null>(null);
$effect(() => {
  const id = artistId;
  const lib = libraryId;
  compositeur = null;
  if (!id) return;
  let perime = false;
  sendJson<ComposerView | null>(`/api/libraries/${lib}/artist-composer/${id}`).then(({ result }) => {
    if (!perime) compositeur = result?.data ?? null;
  });
  return () => { perime = true; };
});
// Discographie en carrousel ou dépliée en grille : le dernier choix est retenu.
let discoDepliee = $state(readLocal("artiste:discographie", "0") === "1");
$effect(() => writeLocal("artiste:discographie", discoDepliee ? "1" : "0"));
// Autre artiste : retour en haut de page.
$effect(() => {
  void artistId;
  untrack(() => defilement?.scrollTo({ top: 0 }));
});

async function loadMore() {
  if (!artistId || suite) return;
  suite = true;
  const base = charges;
  const outcome = await sendJson<PaginatedTracks>(`/api/libraries/${libraryId}/artist-tracks/${artistId}?limit=500&offset=${base.length}`);
  suite = false;
  // Autre artiste, ou fiche relue pendant la requête : cette suite n'est plus la sienne.
  if (base !== charges || !toastFailure(outcome)) return;
  charges = [...base, ...(outcome.result?.data?.tracks ?? [])];
}

// « Various Artists » n'est pas un artiste voisin.
const COMPILATIONS = /^(various artists?|va|artistes? divers|compilations?)$/i;
const similaires = $derived(data.similar.filter((x) => !COMPILATIONS.test(x.name)).slice(0, 10));

// ─── Portrait : sans image, un administrateur la fait chercher (Deezer) à la visite, comme la 0.4 ───
// Sauf « Téléchargement des portraits d'artistes » coupé (Réglages › Réseau) : seul appel réseau automatique.
const portraitAuto = $derived($settingsStore.auto_download_artist_images !== "false");
let portraitTrouve = $state<string | null>(null);
const nomArtiste = $derived(artist?.name ?? "");
const sansPortrait = $derived(!!artist && !artist.thumbnail_path);
$effect(() => {
  portraitTrouve = null;
  if (!artistId || !sansPortrait || !isAdmin || !portraitAuto) return;
  let perime = false;
  sendJson<string | null>(`/api/covers/artists/${artistId}/fetch`, "POST", { name: nomArtiste, library_id: libraryId }).then(({ result }) => {
    if (!perime && result?.data) portraitTrouve = result.data;
  });
  return () => { perime = true; };
});
const portrait = $derived(artist?.thumbnail_path ?? portraitTrouve);

// Teinte de la lueur : le portrait, à défaut la première pochette.
const imageTeinte = $derived(portrait ?? albums.find((a) => a.cover_url)?.cover_url ?? null);

// ─── Chiffres ───
const albumsPropres = $derived(albums.filter((a) => !a.participation));
const participations = $derived(albums.filter((a) => a.participation));
const duree = $derived(artist?.total_duration || tracks.reduce((s, x) => s + (x.duration ?? 0), 0));
const nbAlbums = $derived(albumsPropres.length);
const nbTitres = $derived(resserre ? tracks.length : data.totalTracks - (charges.length - tracks.length) || tracks.length);
// Années de sortie et leurs décennies, chacune menant à sa page (Années).
const ansSortie = $derived([...new Set(albumsPropres.map((a) => a.year ?? 0).filter(isDated))].sort((a, b) => a - b));
const decenniesSortie = $derived([...new Set(ansSortie.map(decadeOf))]);
const lienAnnee = (y: number) => `/library/${libraryId}/years/${decadeOf(y)}?annee=${y}`;
const lienDecennie = (d: number) => `/library/${libraryId}/years/${d}`;
let periodeMenu = $state<{ x: number; y: number; top: number } | null>(null);
const plural = (n: number, un: string, n_: string) => $tc(n, un, n_);

// Trois genres les plus présents dans ses titres.
const genres = $derived.by(() => {
  const n = new Map<string, number>();
  for (const x of tracks) if (x.genre?.trim()) n.set(x.genre.trim(), (n.get(x.genre.trim()) ?? 0) + 1);
  return [...n.entries()].sort((a, b) => b[1] - a[1]).slice(0, 3).map(([g]) => g);
});

// ─── Favoris : l'artiste l'est quand tous ses titres le sont ───
const tousAimes = $derived(tracks.length > 0 && tracks.every((x) => $liked.paths.has(x.path)));
async function toggleFavorite() {
  const aimer = !tousAimes;
  if (!(await liked.setAll(tracks.map((x) => x.path), aimer))) return;
  toasts.push({ type: "success", title: $t(aimer ? "album_view.fav_added" : "album_view.fav_removed"), message: artist?.name ?? "" });
}

// ─── Tous les titres : regroupés par album (année ou nom), sinon à plat ───
// Le dernier tri choisi sur une page d'artiste (#104).
const triRetenu = readSort(readLocal("artiste:tri", null));
let tri = $state<string>(triRetenu?.key ?? "year");
let sens = $state<SortDir>(triRetenu?.dir ?? "desc");
$effect(() => writeLocal("artiste:tri", `${sens}:${tri}`));
const groupe = $derived(tri === "year" || tri === "album");

type Groupe = { cle: string; album: Album | null; titre: string; annee: number | null; cover: string | null; pistes: TrackListRow[] };
const albumsParId = $derived(new Map(tousAlbums.map((a) => [a.id, a])));
const byTitle = (x: string, y: string) => comparerNaturel.compare(sortKey(x), sortKey(y));

const groupes = $derived.by((): Groupe[] => {
  if (!groupe) return [];
  const m = new Map<string, TrackListRow[]>();
  for (const x of tracks) {
    const cle = x.album_id ?? `?${x.album ?? ""}`;
    if (!m.has(cle)) m.set(cle, []);
    m.get(cle)!.push(x);
  }
  const liste = [...m].map(([cle, pistes]): Groupe => {
    const a = albumsParId.get(cle) ?? null;
    const p = pistes[0];
    return {
      cle,
      album: a,
      titre: a?.title ?? p.album ?? $t("artist_view.unknown_album"),
      annee: a?.year ?? (Number(String(p.year ?? "").slice(0, 4)) || null),
      cover: a?.cover_url ?? p.thumbnail_path ?? null,
      pistes: pistes.sort(discOrder),
    };
  });
  const s = sens === "asc" ? 1 : -1;
  return tri === "year"
    ? liste.sort((x, y) => compareYears(x.annee, y.annee, sens === "asc") || byTitle(x.titre, y.titre))
    : liste.sort((x, y) => s * byTitle(x.titre, y.titre));
});
const aPlat = $derived(groupe ? [] : sortTracks(tracks, tri, sens));
// La file de lecture : l'ordre affiché, albums repliés compris.
const ordreLecture = $derived(groupe ? groupes.flatMap((g) => g.pistes) : aPlat);

let ouverts = $state<Set<string>>(new Set());
function openFirst() {
  const premier = groupes[0]?.cle;
  ouverts = new Set(premier ? [premier] : []);
}
function toggleAlbum(cle: string) {
  const s = new Set(ouverts);
  if (!s.delete(cle)) s.add(cle);
  ouverts = s;
}
const toutOuvert = $derived(groupes.length > 0 && groupes.every((g) => ouverts.has(g.cle)));
function toggleAll() {
  ouverts = toutOuvert ? new Set() : new Set(groupes.map((g) => g.cle));
}

// Un nouvel ordre repart du premier album ouvert, comme la maquette.
function changeSort(cle: string) {
  if (tri === cle) sens = sens === "asc" ? "desc" : "asc";
  else {
    tri = cle;
    sens = cle === "year" ? "desc" : "asc";
  }
  openFirst();
}

// L'ordre affiché, pour Maj + clic (le tableau déclare le sien).
const visibles = $derived(groupe ? groupes.flatMap((g) => (ouverts.has(g.cle) ? g.pistes : [])) : aPlat);
$effect(() => {
  if ($viewMode !== "list") return selectionStore.setOrder(visibles.map((x) => ({ id: x.id, track: x })));
});

// Jaquettes par titre : utiles à plat, superflues sous l'en-tête d'album.
let jaquettes = $state(readLocal("artiste:jaquettes", "0") === "1");
// Écart avant un groupe d'album, selon la densité des lignes.
function ecartGroupe(k: number): string {
  if (k === 0) return "mt-2";
  if (!ouverts.has(groupes[k - 1].cle)) return $rowDensity === "airy" ? "mt-2" : "mt-1";
  return $rowDensity === "compact" ? "mt-4" : $rowDensity === "airy" ? "mt-10" : "mt-7";
}

function toggleCovers() {
  jaquettes = !jaquettes;
  writeLocal("artiste:jaquettes", jaquettes ? "1" : "0");
}

const colonnes = $derived(resolveColumns(shownKeys($trackPrefs.track_columns)).filter((c) => c.key !== "artist"));
const largeurs = $derived(readWidths($trackPrefs.track_column_widths));

// Discographie : même ordre que les titres (nom, sinon année récente d'abord).
const discoParNom = $derived(tri === "album" || tri === "title");
const discographie = $derived(
  discoParNom
    ? [...albumsPropres].sort((x, y) => byTitle(x.title, y.title))
    : [...albumsPropres].sort((x, y) => compareYears(x.year, y.year, tri === "year" && sens === "asc") || byTitle(x.title, y.title)),
);

let artistMenu = $state<{ x: number; y: number } | null>(null);
const grille = $derived($viewMode !== "list");

</script>

<!-- Cartes et lignes des sections (hors de DetailPage : sinon ce seraient ses props). -->
{#snippet carteAlbum(a: Album)}<AlbumListItem {libraryId} album={a} />{/snippet}
{#snippet ligneAlbum(a: Album)}<AlbumListRow {libraryId} album={a} />{/snippet}
{#snippet carteArtiste(a: Artist)}<ArtistListItem {libraryId} artist={a} />{/snippet}
{#snippet ligneArtiste(a: Artist)}<ArtistListRow {libraryId} artist={a} />{/snippet}

<!-- En-tête d'album repliable, collé sous la barre tant qu'il est ouvert. -->
{#snippet enteteGroupe(cle: string)}
  {@const g = groupes.find((x) => x.cle === cle)}
  {#if g}
    {@const ouvert = ouverts.has(g.cle)}
    {@const q = g.album ? bestQuality(g.pistes) : null}
    <!-- Le tableau défile de côté : l'en-tête d'album, lui, reste en place. -->
    <div data-groupe={g.cle} role="button" tabindex="0" aria-expanded={ouvert}
         style="transform: translateX(var(--tx, 0px)); max-width: calc(var(--vue, 100%) + 1rem)"
         class="group/gh -mx-2 pl-2 pr-3 py-2.5 flex items-center gap-3.5 rounded-xl cursor-pointer select-none transition-colors hover:bg-(--rg-carte)
                {ouvert ? 'sticky top-15 z-9 mb-1.5 border-b border-(--rg-bd) bg-(--c-fond) dark:bg-zinc-950' : ''}"
         onclick={() => toggleAlbum(g.cle)}
         onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); toggleAlbum(g.cle); } }}>
      <span class="w-8 h-8 shrink-0 flex items-center justify-center rounded-lg text-(--rg-mu) group-hover/gh:text-(--rg-tx) transition-transform duration-200 {ouvert ? '' : '-rotate-90'}">
        <Icon icon="material-symbols:expand-more-rounded" width="22" />
      </span>
      <span class="w-13 h-13 shrink-0 rounded-[9px] overflow-hidden bg-(--rg-s2) shadow-[0_6px_16px_rgba(0,0,0,0.2)] dark:shadow-[0_6px_16px_rgba(0,0,0,0.4)]">
        {#if g.cover}<CoverImg path={g.cover} alt="" class="w-full h-full" />{/if}
      </span>
      <div class="flex-1 min-w-0 flex flex-col gap-0.75">
        <b class="truncate text-[17px] font-extrabold tracking-[-0.01em] text-(--rg-tx)" title={g.titre}>{g.titre}</b>
        <span class="flex items-center gap-2 whitespace-nowrap overflow-hidden text-[13px] text-(--rg-mu)">
          {#if g.annee}<span>{g.annee}</span><span>·</span>{/if}
          <span>{formatNumber(g.pistes.length)} {plural(g.pistes.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
          <span>·</span>
          <span>{listenDuration(g.pistes.reduce((s, x) => s + (x.duration ?? 0), 0), $t)}</span>
          {#if q}<QualityBadge palier={q.palier} texte={q.texte} class="px-1.5 py-0.5 max-sm:hidden" />{/if}
        </span>
      </div>
      {#if g.album}
        <a href={`/library/${libraryId}/albums/${g.album.id}`} onclick={(e) => e.stopPropagation()}
           class="h-8.5 pl-3 pr-2 shrink-0 flex items-center gap-0.5 rounded-[9px] text-[13px] font-semibold transition-colors text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx) @max-[760px]:hidden">
          {$t("artist_view.open_album")}<Icon icon="material-symbols:chevron-right-rounded" width="20" />
        </a>
      {/if}
      <PlayButton size="md" muted={!ouvert} title={$t("artist_view.play_album")} onclick={(e) => { e.stopPropagation(); handleTracksPlay(g.pistes, false, libraryId); }} />
    </div>
  {/if}
{/snippet}

{#snippet grilleTitres(pistes: TrackListRow[], aPlat: boolean)}
  <TrackColumns items={pistes} key={(x) => x.id}>
    {#snippet row(track, i)}
      <AlbumTrackRow {libraryId} {track} tracks={ordreLecture} jaquette={jaquettes} artisteAlbum={artist?.name ?? null}
                     qualites position={i + 1} numero={aPlat ? i + 1 : null}
                     sousTitre={aPlat ? [track.album, track.year].filter(Boolean).join(" · ") : null} />
    {/snippet}
  </TrackColumns>
{/snippet}

{#if !artist}
  <PageState icon="material-symbols:person-outline-rounded" message={$t("artist_view.error")} lien={{ href: retour, label: $t("artist_view.back") }} />

{:else}
<DetailPage bind:defilement image={imageTeinte} retourHref={retour} retourLabel={$t("artist_view.back")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(ordreLecture, false, libraryId)}>
  {#snippet mini()}
    <span class="w-8.5 h-8.5 shrink-0 rounded-full overflow-hidden flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)">
      {#if portrait}<CoverImg path={portrait} alt="" class="w-full h-full" />{:else}<Icon icon="material-symbols:person-rounded" width="18" />{/if}
    </span>
    <b class="truncate text-[15px] text-(--rg-tx)">{artist?.name}</b>
  {/snippet}
  {#snippet barre()}<ViewModeSwitch class="bg-(--rg-carte)/80" /><SelectionToggle />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7">
      <div class="relative w-55 @max-[760px]:w-40 aspect-square shrink-0 rounded-full overflow-hidden shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
        {#if portrait}
          <ImgZoom path={portrait} alt={artist.name} class="block w-full h-full" hint>
            <CoverImg path={portrait} alt={artist.name} size="full" class="w-full h-full" />
          </ImgZoom>
        {:else}
          <div class="w-full h-full flex items-center justify-center text-(--rg-mu) bg-(--rg-s2)">
            <Icon icon="material-symbols:person-rounded" width="96" />
          </div>
        {/if}
        <span class="absolute inset-0 rounded-full ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
      </div>

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex flex-wrap items-center gap-2.5 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          {$t("artist_view.kicker")}
        </div>
        <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                   {artist.name.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" title={artist.name}>{artist.name}</h1>

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          {#if nbAlbums}
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(nbAlbums)}</b> {plural(nbAlbums, "library_head.albums_one", "library_head.albums_n")}</span>
            <span class="text-(--rg-mu2)">·</span>
          {/if}
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(nbTitres)}</b> {plural(nbTitres, "library_head.tracks_one", "library_head.tracks_n")}</span>
          {#if duree}
            <span class="text-(--rg-mu2)">·</span>
            <span>{listenDuration(duree, $t)}</span>
          {/if}
          {#if ansSortie.length}
            {@const lienAn = "hover:text-(--rg-tx) hover:underline underline-offset-4"}
            <span class="text-(--rg-mu2)">·</span>
            <span class="inline-flex items-center gap-1.5">
              <a href={lienAnnee(ansSortie[0])} class={lienAn} title={$t("artist_view.year_link")}>{ansSortie[0]}</a>
              {#if ansSortie.length > 1}
                <span>–</span>
                <a href={lienAnnee(ansSortie.at(-1)!)} class={lienAn} title={$t("artist_view.year_link")}>{ansSortie.at(-1)}</a>
              {/if}
              <button type="button" class="w-6 h-6 rounded-full flex items-center justify-center cursor-pointer transition-colors hover:bg-(--rg-s2) hover:text-(--rg-tx)"
                      aria-label={$t("artist_view.periods")} title={$t("artist_view.periods")} aria-haspopup="menu" aria-expanded={!!periodeMenu}
                      onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); periodeMenu = { x: r.left, y: r.bottom + 6, top: r.top - 6 }; }}>
                <Icon icon="material-symbols:more-horiz" width="18" />
              </button>
            </span>
          {/if}
        </div>

        <InheritedFilters pills={pastillesHeritees} wholeLabel={$t("artist_view.whole_artist")} onwhole={() => changerHerites(NO_FILTERS)} />

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("artist_view.play_all")} disabled={!tracks.length} onclick={() => handleTracksPlay(ordreLecture, false, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
          <RoundButton icon="lucide:wand-sparkles" title={$t("mix_view.start")} disabled={!tracks.length} onclick={() => artist && playArtistMix(libraryId, artist.id, artist.name)} />
          <RoundButton icon={tousAimes ? "material-symbols:favorite-rounded" : "material-symbols:favorite-outline-rounded"} pressed={tousAimes} disabled={!tracks.length}
                       title={$t(tousAimes ? "album_view.fav_remove" : "album_view.fav_add")} onclick={toggleFavorite} />
          <!-- « … » : lire, épingler dans la barre, portrait (administrateurs). -->
          <RoundButton icon="material-symbols:more-horiz" title={$t("album_view.more")}
                       onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); artistMenu = { x: r.left, y: r.bottom + 6 }; }} />
          {#if compositeur}
            <span class="ml-1.5 @max-[760px]:ml-0">
              <ChipLink href={composerHref(libraryId, compositeur.name)} icon="material-symbols:music-note-rounded" title={compositeur.name}
                        label={`${$t("composers_view.kicker")} · ${formatNumber(compositeur.total_albums)} ${plural(compositeur.total_albums, "library_head.albums_one", "library_head.albums_n")}`} />
            </span>
          {/if}
          {#if genres.length}
            <div class="flex flex-wrap gap-1.5 ml-1.5 @max-[760px]:ml-0">
              {#each genres as g (g)}<ChipLink href={`/library/${libraryId}/genres/${encodeURIComponent(g)}`} label={g} title={$t("album_view.genre_title")} />{/each}
            </div>
          {/if}
        </div>
      </div>
    </div>

    <!-- ─── Discographie (recréée quand l'ordre change : sinon le défilement suit la carte accrochée) ─── -->
    {#if albumsPropres.length > 0}
      <CarouselSection class="mt-3" titre={$t("artist_view.discography")}
                       sousTitre={`${formatNumber(albumsPropres.length)} ${plural(albumsPropres.length, "library_head.albums_one", "library_head.albums_n")}`}
                       {grille} items={discographie} cle={(a) => a.id} carte={carteAlbum} ligne={ligneAlbum} reinit={discoParNom} bind:deplie={discoDepliee} />
    {/if}

    <!-- ─── Tous les titres ─── -->
    <section class="mt-12">
      <div class="flex flex-col gap-1 mb-2">
        <h2 class="text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{$t("artist_view.all_tracks")}</h2>
        <span class="text-[13px] text-(--rg-mu)">{$t(groupe ? "artist_view.grouped" : tri === "title" ? "artist_view.flat_title" : "artist_view.flat")}</span>
      </div>

      <div class="flex flex-wrap items-center gap-2.5 pt-1 pb-3.5">
        <span class="mr-auto text-[13px] text-(--rg-mu)"><b class="font-semibold text-(--rg-tx2)">{formatNumber(nbTitres)}</b> {plural(nbTitres, "library_head.tracks_one", "library_head.tracks_n")}{#if duree}{" · "}{listenDuration(duree, $t)}{/if}</span>

        <SegmentedControl variant="discret" label={$t("common.sort")} value={tri} onchange={changeSort}
                          options={[
                            { value: "year", label: $t("artist_view.sort_year"), after: sortArrow("year", tri, sens) },
                            { value: "album", label: $t("artist_view.sort_album"), after: sortArrow("album", tri, sens) },
                            { value: "title", label: $t("artist_view.sort_title"), after: sortArrow("title", tri, sens) },
                          ]} />
        {#if groupe && groupes.length > 1}
          <ToolbarButton icon={toutOuvert ? "material-symbols:unfold-less-rounded" : "material-symbols:unfold-more-rounded"}
                         label={$t(toutOuvert ? "artist_view.collapse_all" : "artist_view.expand_all")} onclick={toggleAll} />
        {/if}
        {#if grille}
          <DisplayMenu {jaquettes} onjaquettes={toggleCovers} />
        {:else}
          <TrackColumnsButton {libraryId} avecLibelle />
        {/if}
      </div>

      {#if tracks.length === 0}
        <p class="py-10 text-center text-sm text-(--rg-mu)">{$t("artist_view.no_tracks")}</p>
      {:else if grille}
        {#if groupe}
          {#each groupes as g, k (g.cle)}
            <div class={ecartGroupe(k)}>
              {@render enteteGroupe(g.cle)}
              {#if ouverts.has(g.cle)}{@render grilleTitres(g.pistes, false)}{/if}
            </div>
          {/each}
        {:else}
          {@render grilleTitres(aPlat, true)}
        {/if}
      {:else}
        <LibraryTrackTable {libraryId} tracks={ordreLecture} columns={colonnes} {largeurs} barreHorizontale sortKey={groupe ? null : tri} sortDir={sens}
                           colle={groupe ? null : 60} positions={groupe} qualites
                           groupes={groupe ? groupes.map((g) => ({ cle: g.cle, pistes: g.pistes, ouvert: ouverts.has(g.cle) })) : null}
                           {enteteGroupe}
                           onsort={(cle, dir) => { tri = cle; sens = dir; openFirst(); }} />
      {/if}

      <!-- Les titres arrivent par pages : la suite à la demande. -->
      {#if charges.length < data.totalTracks}
        <div class="flex justify-center mt-5">
          <ToolbarButton icon={suite ? "material-symbols:progress-activity" : "material-symbols:expand-more-rounded"} disabled={suite}
                         label={$t("server.lib_show_more", { n: formatNumber(Math.min(500, data.totalTracks - charges.length)) })} onclick={loadMore} />
        </div>
      {/if}
    </section>

    {#if participations.length > 0}
      <CarouselSection titre={$t("artist_view.appears_on")} sousTitre={$t("artist_view.appears_on_desc")}
                       {grille} items={participations} cle={(a) => a.id} carte={carteAlbum} ligne={ligneAlbum} />
    {/if}
    {#if similaires.length > 0}
      <CarouselSection titre={$t("album_view.similar_artists")}
                       sousTitre={genres[0] ? $t("album_view.same_genre", { g: genres[0] }) : $t("artist_view.same_genre")}
                       {grille} items={similaires} cle={(a) => a.id} carte={carteArtiste} ligne={ligneArtiste} />
    {/if}
</DetailPage>

{#if periodeMenu}
  {@const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]"}
  {@const titre = "px-3.5 pt-1 pb-1.5 text-[10px] uppercase tracking-widest text-(--rg-mu)"}
  <ContextMenuShell x={periodeMenu.x} y={periodeMenu.y} top={periodeMenu.top} largeur={220} defilant class="w-55" onclose={() => (periodeMenu = null)}>
    <p class={titre}>{$t("artist_view.decades")}</p>
    {#each decenniesSortie as d (d)}
      <a href={lienDecennie(d)} role="menuitem" class={ligne} onclick={() => (periodeMenu = null)}>
        <Icon icon="material-symbols:calendar-month-outline-rounded" width="16" class="text-(--rg-mu)" />{$t("home.decade_name", { d: shortDecade(d) })}
      </a>
    {/each}
    <p class="{titre} mt-1.5 pt-2.5 border-t border-(--rg-bd)">{$t("artist_view.release_years")}</p>
    {#each ansSortie as y (y)}
      <a href={lienAnnee(y)} role="menuitem" class={ligne} onclick={() => (periodeMenu = null)}>
        <Icon icon="material-symbols:event-outline-rounded" width="16" class="text-(--rg-mu)" />{y}
      </a>
    {/each}
  </ContextMenuShell>
{/if}
{#if artistMenu}
  <LibraryItemMenu kind="artist" id={artist.id} title={artist.name} {libraryId} {portrait}
                   x={artistMenu.x} y={artistMenu.y} onclose={() => (artistMenu = null)} />
{/if}
{/if}
