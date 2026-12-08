<script lang="ts">
// Albums de la bibliothèque (0.4) : recherche, puces de filtre, genre, année ou décennie,
// qualité, tri retenu, grille ou liste, sélection multiple et rail A–Z.
import Icon from "@iconify/svelte";
import { untrack } from "svelte";
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { sendJson } from "$lib/api/json";
import { readLocal, writeLocal } from "$lib/utils/storage";
import { debounced } from "$lib/utils/debounced.svelte";
import { albumTier, matchesPick, pickLabel, tierByKey, type QualityPick } from "$lib/utils/quality";
import { genreChoices, matchesGenre, matchesYear, qualityChoices, yearChoices, yearRange, type Facet } from "$lib/utils/facets";
import { shortDecade } from "$lib/utils/period";
import { sortKey, sortLetter, comparerNaturel } from "$lib/utils/sortKey";
import { libraryStore } from "$lib/stores/library/library.store";
import { ordreAlbums } from "$lib/stores/library/albumOrder.store";
import { viewMode } from "$lib/stores/library/viewMode.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
import SearchField from "$lib/components/ui/input/SearchField.svelte";
import FilterChip from "$lib/components/ui/input/FilterChip.svelte";
import FacetFilters from "$lib/components/library/common/FacetFilters.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import TextButton from "$lib/components/ui/button/TextButton.svelte";
import ToolbarButton from "$lib/components/ui/button/ToolbarButton.svelte";
import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import AlphabetNav from "$lib/components/ui/alphabet/AlphabetNav.svelte";
import AlbumListItem from "$lib/components/library/album/AlbumListItem.svelte";
import AlbumListRow from "$lib/components/library/album/AlbumListRow.svelte";
import type { AlbumListRow as AlbumRow } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const isAdmin = $derived(data.me?.user.role === "admin");

// ─── Tri (retenu d'une visite à l'autre) ───
type Tri = "title" | "artist" | "year" | "added";
const TRIS: { cle: Tri; libelle: string; icone: string }[] = [
  { cle: "title", libelle: "albums_view.sort_title", icone: "material-symbols:sort-by-alpha-rounded" },
  { cle: "artist", libelle: "albums_view.sort_artist", icone: "material-symbols:person-outline-rounded" },
  { cle: "year", libelle: "albums_view.sort_year", icone: "material-symbols:calendar-month-outline-rounded" },
  { cle: "added", libelle: "albums_view.sort_added", icone: "material-symbols:schedule-outline-rounded" },
];
const CLE_TRI = "albums:tri";
const triLu = readLocal(CLE_TRI, "title");
let tri = $state<Tri>(TRIS.some((x) => x.cle === triLu) ? (triLu as Tri) : "title");
$effect(() => writeLocal(CLE_TRI, tri));

// ─── Filtres ───
let recherche = $state("");
const cherche = debounced(() => recherche);
let compilations = $state(false);
// `?missing_cover=1` (lien du serveur, menu « Gérer ») ouvre la vue déjà filtrée.
let sansPochette = $state(untrack(() => page.url.searchParams.get("missing_cover") === "1"));
// Depuis la vue Genres : `?genre=Rock`, ou `__sans__` pour les albums sans genre.
let genre = $state<string | null>(untrack(() => page.url.searchParams.get("genre")));
// L'année vient de l'adresse (?annee=1991, depuis un album ; ?annee=1990s pour une décennie) :
// elle se partage et survit au retour.
const annee = $derived(yearRange(page.url.searchParams.get("annee")) ? page.url.searchParams.get("annee") : null);
const plage = $derived(yearRange(annee));

// Depuis l'onglet Qualité : `?quality=hires&group=24/96`, ou le niveau seul.
const qualite = $derived.by((): QualityPick | null => {
  const niveau = tierByKey(page.url.searchParams.get("quality"));
  return niveau ? { tier: niveau.key, group: page.url.searchParams.get("group") } : null;
});

/** Change les filtres portés par l'adresse (année, qualité) sans quitter la page. */
function setParams(change: (p: URLSearchParams) => void) {
  const url = new URL(page.url.href);
  change(url.searchParams);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

function changeFacet(f: Facet, v: string | null) {
  if (f === "genre") genre = v;
  else if (f === "annee") setParams((p) => (v ? p.set("annee", v) : p.delete("annee")));
  // Un niveau choisi au menu remplace un groupe venu de l'onglet Qualité.
  else setParams((p) => {
    p.delete("group");
    if (v) p.set("quality", v);
    else p.delete("quality");
  });
}

const albums = $derived(data.albums);

// Les choix des menus : tous les albums, sans tenir compte des autres filtres.
const genres = $derived(genreChoices(albums));
const annees = $derived(yearChoices(albums.map((a) => a.year)));
const niveaux = $derived(qualityChoices(albums.map((a) => albumTier(a).key)));

// Clés calculées une fois par liste et par tri : la frappe ne fait plus que filtrer.
type Entree = { a: AlbumRow; cle: string; lettre: string; texte: string };
const TRI_FN: Record<Tri, (x: Entree, y: Entree) => number> = {
  title: (x, y) => comparerNaturel.compare(x.cle, y.cle),
  artist: (x, y) => comparerNaturel.compare(x.a.artist ?? "", y.a.artist ?? "") || comparerNaturel.compare(x.cle, y.cle),
  year: (x, y) => (y.a.year ?? 0) - (x.a.year ?? 0) || comparerNaturel.compare(x.cle, y.cle),
  added: (x, y) => String(y.a.created_at).localeCompare(String(x.a.created_at)),
};
const tries = $derived(
  albums.map((a) => ({ a, cle: sortKey(a.title), lettre: sortLetter(a.title), texte: `${a.title} ${a.artist ?? ""} ${a.genre ?? ""}`.toLowerCase() })).sort(TRI_FN[tri]),
);

const sansFormat = $derived($t("quality_view.no_format"));
const filtres = $derived.by(() => {
  const q = cherche.valeur.trim().toLowerCase();
  return tries.filter(({ a, texte }) =>
    (!q || texte.includes(q)) &&
    (!compilations || a.album_type === "compilation") &&
    (!sansPochette || !a.cover_url) &&
    matchesGenre(a.genre, genre) &&
    matchesYear(a.year, plage) &&
    (!qualite || matchesPick(a, qualite, sansFormat)));
});
const visibles = $derived(filtres.map((e) => e.a));

const filtresActifs = $derived(!!recherche.trim() || compilations || sansPochette || !!genre || !!annee || !!qualite);
function clearFilters() {
  recherche = "";
  compilations = sansPochette = false;
  genre = null;
  if (annee || qualite) {
    setParams((p) => ["annee", "quality", "group"].forEach((k) => p.delete(k)));
  }
}

// La page d'un album parcourt ses voisins dans cet ordre.
$effect(() => {
  ordreAlbums.set({ libraryId, ids: visibles.map((a) => a.id) });
});

// ─── Pochettes manquantes : recherche de toute la bibliothèque en tâche de fond (serveur) ───
const manquantes = $derived(albums.filter((a) => !a.cover_url).length);
let recherchePochettes = $state(false);
async function fetchCovers() {
  recherchePochettes = true;
  const { result, error } = await sendJson<boolean>(`/api/covers/libraries/${libraryId}/fetch-all`, "POST");
  recherchePochettes = false;
  if (!result?.valid) {
    toasts.push({ type: "error", title: $t("library_head.covers"), message: error ?? "" });
    return;
  }
  // Le suivi des tâches relit les listes quand la recherche se termine.
  libraryStore.refresh();
  toasts.push({ type: "info", title: $t("library_head.covers"), message: $t("library_head.covers_desc") });
}

// ─── Navigation A–Z (tri par titre seulement) ───
let defilement = $state<HTMLDivElement | null>(null);
const lettres = $derived(new Set(filtres.map((e) => e.lettre)));
const isLetterStart = (i: number) => tri === "title" && (i === 0 || filtres[i - 1].lettre !== filtres[i].lettre);
function goToLetter(l: string) {
  // `scrollIntoView` : les cartes hors écran ont une hauteur présumée (`content-visibility`).
  defilement?.querySelector(`[data-letter="${l}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

</script>

{#if albums.length === 0}
  <!-- Bibliothèque sans album : l'import se fait depuis la gestion des dossiers (administrateurs). -->
  <div class="flex flex-col items-center justify-center py-20 px-6 text-center">
    <div class="w-16 h-16 mb-5 rounded-2xl border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
      <Icon icon="material-symbols:album-outline-rounded" width="30" />
    </div>
    <h3 class="text-base font-semibold text-(--rg-tx) mb-1.5">{$t("library.no_album")}</h3>
    <p class="text-sm text-(--rg-mu) max-w-xs leading-relaxed mb-6">{$t("library.no_album_desc")}</p>
    {#if isAdmin}
      <a href={`/library/${libraryId}/manage`}
         class="h-10 px-4 flex items-center gap-2 rounded-[10px] text-sm font-bold cursor-pointer bg-(--rg-g) text-(--rg-on-g) hover:bg-[#34d673]">
        <Icon icon="material-symbols:create-new-folder-outline-rounded" width="18" />{$t("library.import_folder")}
      </a>
    {/if}
  </div>

{:else}
  <div class="flex flex-col h-full">
    <!-- ─── Outils : une ligne si la place le permet ; sinon recherche + vue en haut, filtres dessous ─── -->
    <div class="@container shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
      <div class="flex flex-wrap items-center gap-2.5">
        <SearchField bind:value={recherche} class="order-1 w-65 @max-6xl:w-auto @max-6xl:flex-1 min-w-36"
                     placeholder={$t("albums_view.filter", { n: formatNumber(albums.length) })} clearLabel={$t("albums_view.clear_filters")} />

        <div class="order-2 @max-6xl:order-4 @max-6xl:basis-full flex flex-wrap items-center gap-2.5">
          <FacetFilters genres={genres} sansGenre years={annees} tiers={niveaux}
                        {genre} {annee} qualite={qualite?.tier ?? null} onchange={changeFacet}
                        qualiteLabel={qualite?.group ? pickLabel($t(`quality_view.tier_${qualite.tier}`), qualite.group) : null} />
          <!-- Très étroit : l'icône seule, le libellé reste en info-bulle. -->
          <FilterChip icon="material-symbols:library-music-outline-rounded" pressed={compilations} title={$t("albums_view.compilations")} onclick={() => (compilations = !compilations)}><span class="@max-xl:hidden">{$t("albums_view.compilations")}</span></FilterChip>
          <FilterChip icon="material-symbols:hide-image-outline-rounded" pressed={sansPochette} title={$t("albums_view.no_cover")} onclick={() => (sansPochette = !sansPochette)}><span class="@max-xl:hidden">{$t("albums_view.no_cover")}</span></FilterChip>

          {#if sansPochette && manquantes > 0}
            <!-- Fonction du serveur : chercher d'un coup les pochettes manquantes sur Deezer. -->
            <ToolbarButton icon={recherchePochettes ? "material-symbols:progress-activity" : "material-symbols:image-search-rounded"}
                           label={$t("ui.chercher_les_pochettes")} labelClass="@max-3xl:hidden" disabled={recherchePochettes} onclick={fetchCovers} />
          {/if}

          {#if filtresActifs}
            <TextButton icon="material-symbols:filter-alt-off-outline-rounded" label={$t("albums_view.clear_filters")} labelClass="@max-3xl:hidden" onclick={clearFilters} />
          {/if}
        </div>

        <span class="order-3 flex-1 @max-6xl:hidden"></span>

        <div class="order-3 flex items-center gap-2.5">
          <MenuSelect value={tri} options={TRIS.map((x) => ({ value: x.cle, label: $t(x.libelle), icon: x.icone }))}
                      onchange={(v) => (tri = v as Tri)} labelClass="@max-xl:hidden" menuClass="w-52.5" />
          <ViewModeSwitch />
          <SelectionToggle />
        </div>
      </div>
    </div>

    <!-- ─── Albums ─── -->
    <div class="flex-1 relative min-h-0">
      <div class="absolute inset-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16" bind:this={defilement}>
        {#if visibles.length === 0}
          <EmptyResult message={plage && !recherche && !compilations && !sansPochette && !genre && !qualite
                         ? $t("library.year_none", { y: plage.decade ? $t("home.decade_name", { d: shortDecade(plage.from) }) : plage.from })
                         : $t("albums_view.no_match")}
                       effacerLabel={$t("albums_view.clear_filters")} oneffacer={filtresActifs ? clearFilters : null} />
        {:else if $viewMode === "grid"}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5 pt-3">
            {#each visibles as album, i (album.id)}
              <div class="relative min-w-0">
                {#if isLetterStart(i)}<span class="absolute -top-3 left-0 h-0 scroll-mt-4" data-letter={sortLetter(album.title)}></span>{/if}
                <AlbumListItem {album} {libraryId} />
              </div>
            {/each}
          </div>
        {:else}
          <div class="flex flex-col pt-2">
            {#each visibles as album, i (album.id)}
              {#if isLetterStart(i)}<span class="h-0 scroll-mt-4" data-letter={sortLetter(album.title)}></span>{/if}
              <AlbumListRow {album} {libraryId} />
            {/each}
          </div>
        {/if}
      </div>

      {#if tri === "title" && visibles.length > 0}
        <AlphabetNav availableLetters={lettres} onletter={goToLetter} toujours />
      {/if}
    </div>
  </div>
{/if}
