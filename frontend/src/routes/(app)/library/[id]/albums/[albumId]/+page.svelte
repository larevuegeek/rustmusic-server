<script lang="ts">
// Page d'un album (0.4) : en-tête teinté par la pochette, titres en grille ou en tableau,
// puis l'artiste et ses voisins. Les fonctions du serveur (épingle, pochette Deezer ou
// envoyée, lecture sur le serveur ou un appareil du réseau, atelier de tags) passent
// par le menu « … » de l'album.
import Icon from "@iconify/svelte";
import { goto } from "$app/navigation";
import { t, tc, lang } from "$lib/i18n/i18n";
import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import { formatLongDate, listenDuration } from "$lib/utils/date";
import { formatSize, formatNumber } from "$lib/utils/format";
import { bestQuality } from "$lib/utils/audioFormat";
import { groupTracks } from "$lib/utils/selectionGroups";
import { soundName } from "$lib/utils/versions";
import { readLocal, writeLocal } from "$lib/utils/storage";
import { sortKey, comparerNaturel, discOrder } from "$lib/utils/sortKey";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import { liked } from "$lib/stores/playlist/like.store";
import { pinsStore } from "$lib/stores/library/pins.store";
import { ordreAlbums } from "$lib/stores/library/albumOrder.store";
import { versions } from "$lib/stores/library/versions.store";
import { selectionStore } from "$lib/stores/library/selection.store";
import { viewMode } from "$lib/stores/library/viewMode.store";
import { rowDensity } from "$lib/stores/library/rowDensity.store";
import { trackPrefs } from "$lib/stores/library/trackColumns.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import { shownKeys, resolveColumns, readWidths, resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import ImgZoom from "$lib/components/ui/tools/ImgZoom.svelte";
import QualityBadge from "$lib/components/ui/text/QualityBadge.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import DisplayMenu from "$lib/components/ui/menu/DisplayMenu.svelte";
import ChipLink from "$lib/components/ui/link/ChipLink.svelte";
import PathChip from "$lib/components/ui/link/PathChip.svelte";
import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import CarouselSection from "$lib/components/ui/carousel/CarouselSection.svelte";
import CollectionContextMenu from "$lib/components/ui/contextmenu/CollectionContextMenu.svelte";
import AlbumSplitHint from "$lib/components/library/album/split/AlbumSplitHint.svelte";
import AlbumSplitPopin from "$lib/components/library/album/split/AlbumSplitPopin.svelte";
import { albumsVersion } from "$lib/actions/library/AlbumSplitAction";
import VersionBadge from "$lib/components/library/quality/VersionBadge.svelte";
import AlbumTrackRow from "$lib/components/library/album/AlbumTrackRow.svelte";
import TrackColumns from "$lib/components/library/common/TrackColumns.svelte";
import AlbumListItem from "$lib/components/library/album/AlbumListItem.svelte";
import AlbumListRow from "$lib/components/library/album/AlbumListRow.svelte";
import ArtistListItem from "$lib/components/library/artist/ArtistListItem.svelte";
import ArtistListRow from "$lib/components/library/artist/ArtistListRow.svelte";
import LibraryTrackTable from "$lib/components/library/track/LibraryTrackTable.svelte";
import TrackColumnsButton from "$lib/components/library/track/TrackColumnsButton.svelte";
import type { AlbumListRow as AlbumRow, AlbumSplitInfo, ArtistListRow as ArtistRow, TrackListRow } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const album = $derived(data.album);
// Un titre présent en plusieurs qualités n'a qu'une ligne : celle à lire.
const tracks = $derived($versions.shown(data.files));
const groupe = $derived(album ? $versions.album(album.id) : null);
const plusieurs = $derived((groupe?.offers.length ?? 0) > 1);
/** « 6 titres n'existent qu'en Qualité CD… », quand c'est la même pour tous. */
const seuls = $derived.by(() => {
  const noms = tracks.map((x) => $versions.mark(x)).filter((m) => m && !m.several).map((m) => soundName(m!.sound, $t));
  if (!noms.length || noms.some((n) => n !== noms[0])) return null;
  return $tc(noms.length, "versions.only_note_one", "versions.only_note_n", { n: noms.length, name: noms[0] });
});
let defilement = $state<HTMLDivElement | null>(null);

// Les épingles de la bibliothèque : le menu de l'album dit « Épingler » ou « Retirer ».
$effect(() => {
  if ($pinsStore.libraryId !== libraryId) pinsStore.load(libraryId);
});

// Un autre album : tri d'origine, haut de page, cache des tags vidé.
let albumVu: string | null = null;
$effect(() => {
  const id = album?.id ?? null;
  void tracks;
  resetTagCache();
  if (id === albumVu) return;
  albumVu = id;
  tri = null;
  sens = "asc";
  defilement?.scrollTo({ top: 0 });
});

// ─── « Cet album semble en contenir deux » : demandé au serveur à chaque relecture des titres ───
let decoupage = $state.raw<AlbumSplitInfo | null>(null);
let separer = $state(false);
$effect(() => {
  const id = album?.id;
  const liste = tracks;
  decoupage = null;
  if (!id || liste.length < 2) return;
  sendJson<AlbumSplitInfo>(`/api/libraries/${libraryId}/albums/${id}/split`).then(({ result }) => {
    if (album?.id === id && tracks === liste) decoupage = result?.data ?? null;
  });
});
function ignorerDecoupage() {
  decoupage = null;
  if (album) void sendOrToast(`/api/libraries/${libraryId}/albums/${album.id}/split/ignore`, "POST");
}

const menuTracks = async () => (album ? groupTracks("album", libraryId, album.id) : []);

// ─── Chiffres de l'album ───
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0) || album?.total_duration || 0);
const poids = $derived(tracks.reduce((s, x) => s + (x.file_size ?? x.size ?? 0), 0));
const nbTitres = $derived(tracks.length || album?.total_tracks || 0);
const titresLibelle = $derived(`${formatNumber(nbTitres)} ${$tc(nbTitres, "library_head.tracks_one", "library_head.tracks_n")}`);
const qualite = $derived(bestQuality(tracks));

// Genres des titres (l'album n'en porte qu'un), chacun mène à sa page.
const genres = $derived.by(() => {
  const vus = new Set<string>();
  for (const x of tracks) if (x.genre?.trim()) vus.add(x.genre.trim());
  if (vus.size === 0 && album?.genre) vus.add(album.genre);
  return [...vus].slice(0, 4);
});

/** Le jeu complet des tags d'un fichier (colonne `tags`, JSON) : champs connus et tags personnalisés. */
function readFileTags(json: string | null | undefined): { champs: Record<string, unknown>; perso: Map<string, string> } | null {
  if (!json) return null;
  try {
    const champs = JSON.parse(json) as Record<string, unknown>;
    const brut = (champs.custom_tags ?? []) as [string, string][];
    return { champs, perso: new Map(brut.map(([k, v]) => [String(k).toUpperCase(), String(v)])) };
  } catch {
    return null;
  }
}

// Date de sortie complète et label, lus dans les tags de la première piste qui les porte.
const fiche = $derived.by(() => {
  let date: string | null = null;
  let label: string | null = null;
  for (const x of tracks) {
    const tg = readFileTags(x.tags);
    if (!tg) continue;
    const { champs, perso } = tg;
    label ??= (champs.publisher as string) || perso.get("LABEL") || perso.get("ORGANIZATION") || perso.get("PUBLISHER") || null;
    date ??= [perso.get("RELEASEDATE"), perso.get("DATE"), champs.year as string, perso.get("ORIGINALDATE")].find((v) => v && /^\d{4}-\d{2}-\d{2}/.test(v)) ?? null;
    if (label && date) break;
  }
  return { date, label };
});
const sortie = $derived.by(() => {
  if (fiche.date) {
    const d = new Date(fiche.date.slice(0, 10) + "T12:00:00");
    if (!isNaN(d.getTime())) return $t("album_view.released_on", { d: formatLongDate(d, $lang) });
  }
  return album?.year ? $t("album_view.released_in", { d: album.year }) : null;
});

// Dossier commun des fichiers (un album en CD1/CD2 remonte d'un cran).
const dossier = $derived.by(() => {
  const parent = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
  const dirs = tracks.map((x) => parent(x.path));
  if (!dirs.length) return null;
  let p = dirs[0];
  for (const d of dirs) {
    while (p && d !== p && !d.startsWith(p + "\\") && !d.startsWith(p + "/")) {
      const q = parent(p);
      p = q === p ? "" : q;
    }
  }
  return p || null;
});

// ─── Favoris : l'album l'est quand tous ses titres le sont ───
const tousAimes = $derived(tracks.length > 0 && tracks.every((x) => $liked.paths.has(x.path)));
async function toggleFavorite() {
  const aimer = !tousAimes;
  // Seuls les titres qui changent d'état sont envoyés au serveur.
  await Promise.all(tracks.filter((x) => $liked.paths.has(x.path) !== aimer).map((x) => liked.toggle(x.path)));
  toasts.push({ type: "success", title: $t(aimer ? "album_view.fav_added" : "album_view.fav_removed"), message: album?.title ?? "" });
}

// ─── Tri des titres : un seul état, partagé par le sélecteur et l'en-tête du tableau ───
let tri = $state<string | null>(null);
let sens = $state<SortDir>("asc");
// Sans numéro dans les tags, l'ordre naturel des noms de fichier (« 2-13 » avant « 10-13 »).
const pistesAlbum = $derived(tracks.every((x) => x.track_number != null) ? tracks : [...tracks].sort(discOrder));
const pistesTriees = $derived(sortTracks(pistesAlbum, tri, sens));

function changeSort(cle: string) {
  if (cle === "n") {
    tri = null;
    sens = "asc";
  } else if (tri === cle) sens = sens === "asc" ? "desc" : "asc";
  else {
    tri = cle;
    sens = "asc";
  }
}
const sortArrow = (cle: string) => (tri === cle ? (sens === "asc" ? "material-symbols:arrow-upward-rounded" : "material-symbols:arrow-downward-rounded") : null);

// Dans l'ordre du disque, un album en plusieurs disques se lit disque par disque.
const disques = $derived.by(() => {
  if (tri !== null) return [{ n: 0, pistes: pistesTriees }];
  const m = new Map<number, TrackListRow[]>();
  for (const x of pistesTriees) {
    const d = x.disc_number || 1;
    if (!m.has(d)) m.set(d, []);
    m.get(d)!.push(x);
  }
  return m.size > 1 ? [...m].map(([n, pistes]) => ({ n, pistes })) : [{ n: 0, pistes: pistesTriees }];
});

// L'ordre affiché, pour Maj + clic (le tableau déclare le sien).
$effect(() => {
  if ($viewMode !== "list") return selectionStore.setOrder(pistesTriees.map((x) => ({ id: x.id, track: x })));
});

// Jaquettes de la vue grille, retenues d'une visite à l'autre.
let jaquettes = $state(readLocal("album:jaquettes", "1") !== "0");
function toggleCovers() {
  jaquettes = !jaquettes;
  writeLocal("album:jaquettes", jaquettes ? "1" : "0");
}

// Colonnes du tableau : les mêmes que l'onglet Morceaux.
const colonnes = $derived(resolveColumns(shownKeys($trackPrefs.track_columns)).filter((c) => c.key !== "artist"));
const largeurs = $derived(readWidths($trackPrefs.track_column_widths));

// ─── Autour de l'album : albums et artistes de la bibliothèque, chargés une fois par bibliothèque ───
let tousAlbums = $state<AlbumRow[]>([]);
let tousArtistes = $state<ArtistRow[]>([]);
let autourDe = "";
$effect(() => {
  const id = libraryId;
  const cle = `${id}:${$albumsVersion}`;
  if (cle === autourDe) return;
  autourDe = cle;
  Promise.all([
    versions.albums(`/api/libraries/${id}/albums`),
    sendJson<ArtistRow[]>(`/api/libraries/${id}/artists`),
  ]).then(([als, ars]) => {
    if (autourDe !== cle) return;
    tousAlbums = als;
    tousArtistes = ars.result?.data ?? [];
  });
});

const artiste = $derived(album?.artist_id ? tousArtistes.find((a) => a.id === album.artist_id) ?? null : null);
const byTitle = (x: AlbumRow, y: AlbumRow) => comparerNaturel.compare(sortKey(x.title), sortKey(y.title));

let triAutres = $state<"year" | "title">("year");
const autresAlbums = $derived.by(() => {
  const a = album;
  if (!a?.artist_id) return [];
  const liste = tousAlbums.filter((x) => x.artist_id === a.artist_id && x.id !== a.id);
  return triAutres === "year" ? liste.sort((x, y) => (y.year ?? 0) - (x.year ?? 0) || byTitle(x, y)) : liste.sort(byTitle);
});

/** Un tirage de `n` éléments sans remise (Fisher-Yates partiel). */
function randomSample<T>(list: T[], n: number): T[] {
  const copy = [...list];
  for (let i = 0; i < Math.min(n, copy.length); i++) {
    const j = i + Math.floor(Math.random() * (copy.length - i));
    [copy[i], copy[j]] = [copy[j], copy[i]];
  }
  return copy.slice(0, n);
}

// Dix au hasard, tirés une fois par album : deux albums du même genre ne proposent pas la même sélection.
let similaires = $state<AlbumRow[]>([]);
let artistesSimilaires = $state<ArtistRow[]>([]);
let dernierTirage = "";
$effect(() => {
  const a = album;
  const als = tousAlbums;
  const ars = tousArtistes;
  const cle = `${a?.id}:${als.length}:${ars.length}`;
  if (!a || cle === dernierTirage) return;
  dernierTirage = cle;
  const genre = a.genre?.toLowerCase();
  if (!genre) {
    similaires = [];
    artistesSimilaires = [];
    return;
  }
  const memeGenre = als.filter((x) => x.genre?.toLowerCase() === genre && x.artist_id !== a.artist_id);
  similaires = randomSample(memeGenre, 10);
  const ids = new Set(memeGenre.map((x) => x.artist_id).filter(Boolean));
  artistesSimilaires = randomSample(ars.filter((x) => ids.has(x.id)), 10);
});

// ─── Précédent / suivant : l'ordre de la vue Albums, sinon l'ordre alphabétique ───
const ordre = $derived.by(() => {
  const o = $ordreAlbums;
  if (o && o.libraryId === libraryId && album && o.ids.includes(album.id)) return o.ids;
  return [...tousAlbums].sort(byTitle).map((x) => x.id);
});
const rang = $derived(album ? ordre.indexOf(album.id) : -1);
const precedent = $derived(rang > 0 ? ordre[rang - 1] : null);
const suivant = $derived(rang >= 0 && rang < ordre.length - 1 ? ordre[rang + 1] : null);

let albumMenu = $state<{ x: number; y: number } | null>(null);
const grille = $derived($viewMode !== "list");
const albumType = $derived(album && ["single", "ep", "compilation"].includes(album.album_type) ? album.album_type : "album");
</script>

<!-- Cartes et lignes des sections (déclarées hors de DetailPage : sinon ce seraient ses props). -->
{#snippet carteAlbum(a: AlbumRow)}<AlbumListItem {libraryId} album={a} />{/snippet}
{#snippet ligneAlbum(a: AlbumRow)}<AlbumListRow {libraryId} album={a} />{/snippet}
{#snippet carteArtiste(a: ArtistRow)}<ArtistListItem {libraryId} artist={a} />{/snippet}
{#snippet ligneArtiste(a: ArtistRow)}<ArtistListRow {libraryId} artist={a} />{/snippet}
{#snippet triAutresSeg()}
  <SegmentedControl variant="discret" label={$t("album_view.sort_year")} value={triAutres} onchange={(v) => (triAutres = v as "year" | "title")}
                    options={[{ value: "year", label: $t("album_view.sort_year") }, { value: "title", label: $t("album_view.sort_title") }]} />
{/snippet}

{#if !album}
  <PageState icon="material-symbols:album-outline" message={$t("album_view.error")} lien={{ href: `/library/${libraryId}/albums`, label: $t("album_view.back") }} />

{:else}
<DetailPage bind:defilement image={album.cover_url ?? album.thumbnail_path} retourHref={`/library/${libraryId}/albums`} retourLabel={$t("album_view.back")}
            playLabel={$t("album_view.play")} onplay={() => handleTracksPlay(pistesAlbum, false, libraryId)}>
  {#snippet mini()}
    <span class="w-8.5 h-8.5 shrink-0 rounded-[7px] overflow-hidden bg-(--rg-s2)">
      {#if album?.cover_url}<CoverImg path={album.cover_url} alt="" class="w-full h-full" />{/if}
    </span>
    <b class="truncate text-[15px] text-(--rg-tx)">{album?.title}</b>
    <span class="shrink-0 text-[13px] text-(--rg-mu) max-sm:hidden">{album?.artist ?? ""}</span>
  {/snippet}
  {#snippet barre()}
    <ViewModeSwitch class="bg-(--rg-carte)/80" />
    <SelectionToggle />
    <div class="flex gap-0.5">
      {#each [{ id: precedent, i: "material-symbols:chevron-left-rounded", l: "album_view.prev" }, { id: suivant, i: "material-symbols:chevron-right-rounded", l: "album_view.next" }] as o (o.l)}
        <button type="button" disabled={!o.id} title={$t(o.l)} aria-label={$t(o.l)}
                class="w-8 h-8 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx) disabled:opacity-30 disabled:cursor-default disabled:hover:bg-transparent"
                onclick={() => o.id && goto(`/library/${libraryId}/albums/${o.id}`)}>
          <Icon icon={o.i} width="22" />
        </button>
      {/each}
    </div>
  {/snippet}

  {#if decoupage?.hint}
    <AlbumSplitHint {tracks} groups={decoupage.groups} onopen={() => (separer = true)} onignore={ignorerDecoupage} />
  {/if}

  <!-- ─── En-tête ─── -->
  <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7">
    <div class="relative w-58 @max-[760px]:w-45 aspect-square shrink-0 rounded-[14px] overflow-hidden shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
      {#if album.cover_url}
        <ImgZoom path={album.cover_url} alt={album.title} class="block w-full h-full" hint>
          <CoverImg path={album.cover_url} alt={album.title} size="full" class="w-full h-full" />
        </ImgZoom>
      {:else}
        <div class="w-full h-full flex items-center justify-center text-(--rg-mu2) shadow-[inset_0_0_0_1px_var(--rg-bd)]
                    bg-[repeating-linear-gradient(135deg,var(--rg-s2)_0_10px,var(--rg-carte)_10px_20px)]">
          <Icon icon="material-symbols:album-outline" width="64" />
        </div>
      {/if}
      <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
    </div>

    <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
      <div class="flex flex-wrap items-center gap-2.5 text-xs font-bold tracking-widest uppercase text-(--rg-tx2)">
        {$t(`album_view.type_${albumType}`)}
        {#if qualite && !plusieurs}<QualityBadge palier={qualite.palier} texte={qualite.texte} class="px-2 py-0.75" />{/if}
      </div>

      <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-3 text-(--rg-tx)
                 {album.title.length > 40 ? 'text-[44px] @max-[760px]:text-[30px]' : 'text-[56px] @max-[760px]:text-[38px]'}" title={album.title}>{album.title}</h1>

      <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
        {#if album.artist_id}
          <a href={`/library/${libraryId}/artists/${album.artist_id}`} class="flex items-center gap-2 min-w-0 font-bold text-(--rg-tx) hover:underline underline-offset-2">
            <span class="w-6.5 h-6.5 shrink-0 rounded-full overflow-hidden flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)">
              {#if artiste?.thumbnail_path}
                <CoverImg path={artiste.thumbnail_path} alt="" class="w-full h-full" />
              {:else}
                <Icon icon="material-symbols:person-rounded" width="16" />
              {/if}
            </span>
            <span class="truncate">{album.artist || $t("album_view.unknown_artist")}</span>
          </a>
        {:else}
          <span class="font-bold text-(--rg-tx)">{album.artist || $t("album_view.unknown_artist")}</span>
        {/if}
        {#if album.year}
          <span class="text-(--rg-mu2)">·</span>
          <a href={`/library/${libraryId}/albums?annee=${album.year}`} class="hover:text-(--rg-tx) hover:underline underline-offset-2"
             title={$t("album_view.year_title", { y: album.year })}>{album.year}</a>
        {/if}
        <span class="text-(--rg-mu2)">·</span>
        <span>{titresLibelle}</span>
        {#if duree}<span class="text-(--rg-mu2)">·</span><span>{listenDuration(duree, $t)}</span>{/if}
        {#if poids}<span class="text-(--rg-mu2)">·</span><span>{formatSize(poids)}</span>{/if}
      </div>

      {#if groupe && plusieurs}<VersionBadge album={groupe} titre={album.title} />{/if}

      <div class="flex flex-wrap items-center gap-2.5 mt-2">
        <PlayButton label={$t("album_view.play")} onclick={() => handleTracksPlay(pistesAlbum, false, libraryId)} />
        <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} onclick={() => handleTracksPlay(pistesAlbum, true, libraryId)} />
        <RoundButton icon={tousAimes ? "material-symbols:favorite-rounded" : "material-symbols:favorite-outline-rounded"} pressed={tousAimes}
                     title={$t(tousAimes ? "album_view.fav_remove" : "album_view.fav_add")} onclick={toggleFavorite} />
        <RoundButton icon="material-symbols:more-horiz" title={$t("album_view.more")}
                     onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); albumMenu = { x: r.left, y: r.bottom + 6 }; }} />
        {#if genres.length}
          <div class="flex flex-wrap gap-1.5 ml-1.5 @max-[760px]:ml-0">
            {#each genres as g (g)}<ChipLink href={`/library/${libraryId}/genres/${encodeURIComponent(g)}`} label={g} title={$t("album_view.genre_title")} />{/each}
          </div>
        {/if}
      </div>
    </div>
  </div>

  {#if seuls}<p class="pb-4 text-[13.5px] text-(--rg-mu)">{seuls}</p>{/if}

  <!-- ─── Titres ─── -->
  <div class="flex flex-wrap items-center gap-2.5 pt-1 pb-3.5">
    <span class="mr-auto text-[13px] text-(--rg-mu)"><b class="font-semibold text-(--rg-tx2)">{formatNumber(nbTitres)}</b> {$tc(nbTitres, "library_head.tracks_one", "library_head.tracks_n")}{#if duree}{" · "}{listenDuration(duree, $t)}{/if}</span>

    {#if tracks.length > 1}
      <SegmentedControl variant="discret" label={$t("common.sort")} value={tri ?? "n"} onchange={changeSort}
                        options={[
                          { value: "n", label: $t("album_view.sort_number") },
                          { value: "title", label: $t("album_view.sort_title"), after: sortArrow("title") },
                          { value: "duration", label: $t("album_view.sort_duration"), after: sortArrow("duration") },
                        ]} />
    {/if}
    {#if grille}
      <DisplayMenu {jaquettes} onjaquettes={toggleCovers} />
    {:else}
      <TrackColumnsButton {libraryId} avecLibelle />
    {/if}
  </div>

  {#if tracks.length === 0}
    <p class="py-10 text-center text-sm text-(--rg-mu)">{$t("album_view.no_tracks")}</p>
  {:else if grille}
    {#each disques as d (d.n)}
      {#if d.n}
        <p class="flex items-center gap-2 pt-4 pb-2 px-3 text-xs font-bold uppercase tracking-[0.08em] text-(--rg-mu2) first:pt-0">
          <Icon icon="material-symbols:album-outline" width="16" />{$t("album_view.disc", { n: d.n })}
        </p>
      {/if}
      <TrackColumns items={d.pistes} key={(x) => x.id}>
        {#snippet row(track, i)}
          <AlbumTrackRow {libraryId} {track} tracks={pistesTriees} jaquette={jaquettes} artisteAlbum={album.artist} qualites position={tri === null ? i + 1 : null} />
        {/snippet}
      </TrackColumns>
    {/each}
  {:else}
    <LibraryTrackTable {libraryId} tracks={pistesTriees} columns={colonnes} {largeurs} barreHorizontale sortKey={tri} sortDir={sens} colle={60} positions={tri === null} qualites
                       onsort={(cle, dir) => { tri = cle; sens = dir; }} />
  {/if}

  <!-- ─── Fiche : sortie, label, dossier ─── -->
  {#if sortie || fiche.label || dossier}
    <div class="flex flex-wrap items-center gap-x-6 gap-y-2 pt-5 px-3 text-[13px] text-(--rg-mu)">
      {#if sortie}<span>{sortie}</span>{/if}
      {#if fiche.label}<span>{$t("album_view.label")} <b class="font-semibold text-(--rg-tx2)">{fiche.label}</b></span>{/if}
      {#if dossier}<PathChip chemin={dossier} />{/if}
    </div>
  {/if}

  {#if album.notes}
    <section class="mt-12">
      <h2 class="mb-2 text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{$t("album_view.about")}</h2>
      <p class="max-w-3xl text-sm leading-relaxed text-(--rg-mu)">{album.notes}</p>
    </section>
  {/if}

  {#if autresAlbums.length > 0}
    <CarouselSection titre={album.artist ? $t("album_view.other_albums", { a: album.artist }) : $t("album_view.other_albums_same")}
                     sousTitre={`${formatNumber(autresAlbums.length)} ${$tc(autresAlbums.length, "library_head.albums_one", "library_head.albums_n")}`}
                     {grille} items={autresAlbums} cle={(a) => a.id} carte={carteAlbum} ligne={ligneAlbum} extra={triAutresSeg} reinit={triAutres} />
  {/if}
  {#if similaires.length > 0}
    <CarouselSection titre={$t("album_view.similar_albums")} sousTitre={$t("album_view.same_genre", { g: album.genre ?? "" })}
                     {grille} items={similaires} cle={(a) => a.id} carte={carteAlbum} ligne={ligneAlbum} />
  {/if}
  {#if artistesSimilaires.length > 0}
    <CarouselSection titre={$t("album_view.similar_artists")} sousTitre={$t("album_view.same_genre", { g: album.genre ?? "" })}
                     {grille} items={artistesSimilaires} cle={(a) => a.id} carte={carteArtiste} ligne={ligneArtiste} />
  {/if}
</DetailPage>

{#if separer}
  <AlbumSplitPopin {libraryId} albumId={album.id} title={album.title} onclose={() => (separer = false)} />
{/if}

{#if albumMenu}
  <CollectionContextMenu
    title={album.title}
    type="album"
    loadTracks={menuTracks}
    x={albumMenu.x}
    y={albumMenu.y}
    onclose={() => (albumMenu = null)}
    onedittags={() => goto(`/library/${libraryId}/tags?album=${album?.id}`)}
    albumId={album.id}
    artistName={album.artist}
    {libraryId}
  />
{/if}
{/if}
