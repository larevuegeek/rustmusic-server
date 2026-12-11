<script lang="ts">
// Artistes de la bibliothèque (0.4) : rayon Artistes / Compositeurs, recherche, panneau Filtres
// (taille, genres, décennies, qualité, formats, sans portrait), tri retenu, grille ou liste,
// sélection multiple et rail A–Z.
import Icon from "@iconify/svelte";
import { onDestroy } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { t, lang } from "$lib/i18n/i18n";
import { libraryHeader } from "$lib/stores/library/libraryHeader";
import { handleRandomMix } from "$lib/actions/library/PlayAction";
import { formatNumber } from "$lib/utils/format";
import { searchFold } from "$lib/utils/text";
import { sendJson } from "$lib/api/json";
import { shortDecade } from "$lib/utils/period";
import { BEFORE, FIRST_DECADE } from "$lib/utils/genreFilter";
import {
  artistMatches, countFilters, filtersQuery, listPills, narrowsArtistTracks, readListFilters, writeListFilters, NO_FILTERS, type ListFilters,
} from "$lib/utils/listFilters";
import { readLocal, writeLocal } from "$lib/utils/storage";
import { sortKey, sortLetter, comparerNaturel } from "$lib/utils/sortKey";
import { debounced } from "$lib/utils/debounced.svelte";
import { viewMode } from "$lib/stores/library/viewMode.store";
import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
import SearchField from "$lib/components/ui/input/SearchField.svelte";
import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import TitleTabs from "$lib/components/ui/input/TitleTabs.svelte";
import FilterBar from "$lib/components/library/filters/FilterBar.svelte";
import ArtistFilterPanel from "$lib/components/library/artist/ArtistFilterPanel.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import AlphabetNav from "$lib/components/ui/alphabet/AlphabetNav.svelte";
import ArtistListItem from "$lib/components/library/artist/ArtistListItem.svelte";
import ArtistListRow from "$lib/components/library/artist/ArtistListRow.svelte";
import ComposerListItem from "$lib/components/library/composer/ComposerListItem.svelte";
import ComposerListRow from "$lib/components/library/composer/ComposerListRow.svelte";
import type { ArtistFacets, ArtistListRow as Artist, ComposerView } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const isAdmin = $derived(data.me?.user.role === "admin");
const artistes = $derived(data.artists);
const compositeurs = $derived(data.composers);
// Artistes d'album (#61) : ceux qui portent au moins un album (tag « artiste de l'album »,
// à défaut le premier artiste des pistes) ; une liste plus courte que tous les artistes.
const artistesAlbum = $derived(artistes.filter((a) => a.total_albums > 0));

// ─── Tri (retenu d'une visite à l'autre) ───
type Tri = "name" | "albums" | "tracks" | "duration";
const TRIS: { cle: Tri; libelle: string; icone: string }[] = [
  { cle: "name", libelle: "artists_view.sort_name", icone: "material-symbols:sort-by-alpha-rounded" },
  { cle: "albums", libelle: "artists_view.sort_albums", icone: "material-symbols:album-outline-rounded" },
  { cle: "tracks", libelle: "artists_view.sort_tracks", icone: "material-symbols:music-note-rounded" },
  { cle: "duration", libelle: "artists_view.sort_duration", icone: "material-symbols:schedule-outline-rounded" },
];
const CLE_TRI = "artistes:tri";
const triLu = readLocal(CLE_TRI, "name");
let tri = $state<Tri>(TRIS.some((x) => x.cle === triLu) ? (triLu as Tri) : "name");
$effect(() => writeLocal(CLE_TRI, tri));

// ─── Filtres ───
let recherche = $state("");
const cherche = debounced(() => recherche);
// Dans l'adresse, comme Albums et Genres : ils survivent au retour depuis une fiche, qui les reprend.
const filtresListe = $derived(readListFilters(page.url.searchParams));
function appliquer(f: ListFilters) {
  const url = new URL(page.url.href);
  writeListFilters(url.searchParams, f);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}
let panneau = $state(false);
const nomDecennie = (d: number) => (d === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : $t("home.decade_name", { d: shortDecade(d) }));
const pastilles = $derived(listPills(filtresListe, appliquer, $t, nomDecennie, (n) => $t("filters.pill_min_albums", { n })));
const nbFiltres = $derived(countFilters(filtresListe));
const filtresActifs = $derived(!!recherche.trim() || nbFiltres > 0);
function clearFilters() {
  recherche = "";
  appliquer(NO_FILTERS);
}
// La fiche d'un artiste reprend les filtres de ses titres (pas la taille ni le portrait).
const suiteFiltres = $derived(filtersQuery({ ...filtresListe, min: 1, flags: filtresListe.flags.filter((x) => x !== "no_portrait") }));

// ─── Tous les artistes, artistes d'album ou compositeurs : l'adresse (`?mode=…`, aussi atteinte
// par /composers), sinon le dernier choix ───
const CLE_MODE = "artistes:rayon";
const mode = $derived(page.url.searchParams.get("mode") ?? readLocal(CLE_MODE, "artists"));
const parCompositeur = $derived(mode === "composers" && compositeurs.length > 0);
const parAlbum = $derived(mode === "album_artists");
const liste = $derived(parCompositeur ? compositeurs : parAlbum ? artistesAlbum : artistes);
// Le choix n'a de sens que si les listes diffèrent.
const montrerRayons = $derived(compositeurs.length > 0 || artistesAlbum.length !== artistes.length);
function setTab(v: string) {
  writeLocal(CLE_MODE, v);
  const url = new URL(page.url.href);
  // Un autre rayon repart sans filtre (une seule navigation, l'adresse garde le rayon).
  if (v !== mode) {
    recherche = "";
    writeListFilters(url.searchParams, NO_FILTERS);
  }
  url.searchParams.set("mode", v);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

// Clés calculées une fois par liste et par tri : la frappe ne fait plus que filtrer.
type Entree = { a: Artist | ComposerView; cle: string; lettre: string; nom: string };
const byName = (x: Entree, y: Entree) => comparerNaturel.compare(x.cle, y.cle);
const TRI_FN: Record<Tri, (x: Entree, y: Entree) => number> = {
  name: byName,
  albums: (x, y) => y.a.total_albums - x.a.total_albums || byName(x, y),
  tracks: (x, y) => y.a.total_tracks - x.a.total_tracks || byName(x, y),
  duration: (x, y) => (y.a.total_duration ?? 0) - (x.a.total_duration ?? 0) || byName(x, y),
};
const tries = $derived(
  (liste as (Artist | ComposerView)[])
    .map((a: Artist | ComposerView) => ({ a, cle: sortKey(a.name), lettre: sortLetter(a.name), nom: searchFold(a.name) }))
    .sort(TRI_FN[tri]),
);

// ─── Combinaisons des titres de chaque artiste : lues au premier besoin (panneau ouvert ou
// filtre de titres dans l'adresse), relues avec la liste (scan terminé) ───
// `raw` : la liste gardée telle quelle, pour la comparer (un état profond la remplacerait par un proxy).
let facettes = $state.raw<{ pour: unknown; f: ArtistFacets } | null>(null);
const facets = $derived(facettes?.pour === artistes ? facettes.f : null);
let demande: unknown = null;
const besoinFacettes = $derived(!parCompositeur && (panneau || narrowsArtistTracks(filtresListe)));
$effect(() => {
  const pour = artistes;
  if (!besoinFacettes || facets || demande === pour) return;
  demande = pour;
  sendJson<ArtistFacets>(`/api/libraries/${libraryId}/artists/facets`).then(({ result }) => {
    if (demande === pour) facettes = { pour, f: result?.data ?? { genres: [], artists: {} } };
  });
});
// Filtres de titres sans leurs combinaisons : on attend plutôt que de tout montrer.
const attente = $derived(!parCompositeur && narrowsArtistTracks(filtresListe) && !facets);

// Retenus par les filtres, recherche à part : leur nombre est celui du champ.
const retenus = $derived.by(() => {
  if (attente) return [];
  return tries.filter((e) => {
    const id = parCompositeur ? undefined : (e.a as Artist).id;
    return artistMatches(e.a, filtresListe, facets && id ? { list: facets.artists[id], genres: facets.genres } : undefined);
  });
});
const filtres = $derived.by(() => {
  const q = searchFold(cherche.valeur.trim());
  return q ? retenus.filter((e) => e.nom.includes(q)) : retenus;
});
const visibles = $derived(filtres.map((e) => e.a));
const visiblesArtistes = $derived(parCompositeur ? [] : (visibles as Artist[]));
const visiblesCompositeurs = $derived(parCompositeur ? (visibles as ComposerView[]) : []);

// En-tête : mix au hasard à la place d'« Ajouter un dossier » (#86).
$effect(() => {
  const id = libraryId;
  libraryHeader.update((h) => ({ ...h, action: { cle: "genres_view.random_mix", icone: "material-symbols:shuffle-rounded", lancer: () => handleRandomMix(id) } }));
});
onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null })));

// ─── Navigation A–Z (tri par nom seulement) ───
let defilement = $state<HTMLDivElement | null>(null);
const lettres = $derived(new Set(filtres.map((e) => e.lettre)));
const isLetterStart = (i: number) => tri === "name" && (i === 0 || filtres[i - 1].lettre !== filtres[i].lettre);
function goToLetter(l: string) {
  // `scrollIntoView` : les cartes hors écran ont une hauteur présumée (`content-visibility`).
  defilement?.querySelector(`[data-letter="${l}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

</script>

{#if artistes.length === 0}
  <div class="flex flex-col items-center justify-center py-20 px-6 text-center">
    <div class="w-16 h-16 mb-5 rounded-full border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
      <Icon icon="material-symbols:mic-external-on-outline-rounded" width="30" />
    </div>
    <h3 class="text-base font-semibold text-(--rg-tx) mb-1.5">{$t("library.no_artist")}</h3>
    <p class="text-sm text-(--rg-mu) max-w-xs leading-relaxed mb-6">{$t("library.no_artist_desc")}</p>
    <!-- Importer, c'est ajouter un dossier du serveur : la page « Gérer », réservée aux administrateurs. -->
    {#if isAdmin}
      <a href="/library/{libraryId}/manage" class="h-10 px-4 flex items-center gap-2 rounded-[10px] text-sm font-bold cursor-pointer bg-(--rg-g) text-(--rg-on-g) hover:bg-[#34d673]">
        <Icon icon="material-symbols:create-new-folder-outline-rounded" width="18" />{$t("library.import_folder")}
      </a>
    {/if}
  </div>

{:else}
  <div class="flex flex-col h-full">
    <!-- ─── Outils : une ligne si la place le permet ; sinon recherche + vue en haut, filtres dessous ─── -->
    <div class="@container relative z-20 shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
      {#if montrerRayons}
        <!-- Les rayons en titres, comme une rubrique, au-dessus des outils. -->
        <TitleTabs class="mb-5" label={$t("composers_view.mode_label")} value={parCompositeur ? "composers" : parAlbum ? "album_artists" : "artists"} onchange={setTab}
                   options={[
                     { value: "artists", label: $t("composers_view.mode_artists"), count: formatNumber(artistes.length) },
                     { value: "album_artists", label: $t("composers_view.mode_album_artists"), count: formatNumber(artistesAlbum.length) },
                     ...(compositeurs.length ? [{ value: "composers", label: $t("composers_view.mode_composers"), count: formatNumber(compositeurs.length) }] : []),
                   ]} />
      {/if}
      <div class="flex flex-wrap items-center gap-2.5">
        <SearchField bind:value={recherche} class="order-1 w-65 @max-6xl:w-auto @max-6xl:flex-1 min-w-36"
                     placeholder={$t(parCompositeur ? "composers_view.filter" : "artists_view.filter", { n: formatNumber(attente ? liste.length : retenus.length) })}
                     clearLabel={$t("artists_view.clear_filters")} />

        <div class="order-2 @max-2xl:order-4 @max-2xl:basis-full flex flex-wrap items-center gap-2.5">
          <FilterBar bind:open={panneau} count={nbFiltres} pills={pastilles} clearable={filtresActifs} onclear={clearFilters}>
            {#snippet panel()}
              <ArtistFilterPanel artists={liste} {facets} trackFilters={!parCompositeur} filters={filtresListe}
                                 onclose={() => (panneau = false)} onapply={(f) => { appliquer(f); panneau = false; }} />
            {/snippet}
          </FilterBar>
        </div>

        <span class="order-3 flex-1 @max-6xl:hidden"></span>

        <div class="order-3 flex items-center gap-2.5">
          <MenuSelect value={tri} options={TRIS.map((x) => ({ value: x.cle, label: $t(x.libelle), icon: x.icone }))} onchange={(v) => (tri = v as Tri)} labelClass="@max-xl:hidden" menuClass="w-52.5" />
          <ViewModeSwitch />
          {#if !parCompositeur}<SelectionToggle />{/if}
        </div>
      </div>
    </div>

    <!-- ─── Artistes ─── -->
    <div class="flex-1 relative min-h-0">
      <div class="absolute inset-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16" bind:this={defilement}>
        {#if attente}
          <div class="flex items-center justify-center py-20 text-(--rg-mu)">
            <Icon icon="material-symbols:progress-activity" width="26" class="animate-spin" />
          </div>
        {:else if visibles.length === 0}
          <EmptyResult message={$t("artists_view.no_match")} effacerLabel={$t("artists_view.clear_filters")} oneffacer={filtresActifs ? clearFilters : null} />
        {:else if $viewMode === "grid"}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-x-5 gap-y-7 pt-3">
            {#each visiblesCompositeurs as composer, i (composer.name)}
              <div class="relative min-w-0">
                {#if isLetterStart(i)}<span class="absolute -top-3 left-0 h-0 scroll-mt-4" data-letter={sortLetter(composer.name)}></span>{/if}
                <ComposerListItem {composer} {libraryId} />
              </div>
            {/each}
            {#each visiblesArtistes as artist, i (artist.id)}
              <div class="relative min-w-0">
                {#if isLetterStart(i)}<span class="absolute -top-3 left-0 h-0 scroll-mt-4" data-letter={sortLetter(artist.name)}></span>{/if}
                <ArtistListItem {artist} {libraryId} query={suiteFiltres} />
              </div>
            {/each}
          </div>
        {:else}
          <div class="flex flex-col pt-2">
            {#each visiblesCompositeurs as composer, i (composer.name)}
              {#if isLetterStart(i)}<span class="h-0 scroll-mt-4" data-letter={sortLetter(composer.name)}></span>{/if}
              <ComposerListRow {composer} {libraryId} />
            {/each}
            {#each visiblesArtistes as artist, i (artist.id)}
              {#if isLetterStart(i)}<span class="h-0 scroll-mt-4" data-letter={sortLetter(artist.name)}></span>{/if}
              <ArtistListRow {artist} {libraryId} query={suiteFiltres} />
            {/each}
          </div>
        {/if}
      </div>

      {#if tri === "name" && visibles.length > 0}
        <AlphabetNav availableLetters={lettres} onletter={goToLetter} toujours />
      {/if}
    </div>
  </div>
{/if}
