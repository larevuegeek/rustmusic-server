<script lang="ts">
// Albums de la bibliothèque (0.4) : recherche, panneau Filtres (genres, décennies, qualité,
// formats, compilations, sans pochette, sans genre ; dans l'adresse), tri retenu, grille ou
// liste, sélection multiple et rail A–Z.
import Icon from "@iconify/svelte";
import { onDestroy } from "svelte";
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { searchFold } from "$lib/utils/text";
import { sendJson } from "$lib/api/json";
import { libraryHeader } from "$lib/stores/library/libraryHeader";
import { handleRandomMix } from "$lib/actions/library/PlayAction";
import { readLocal, writeLocal } from "$lib/utils/storage";
import { debounced } from "$lib/utils/debounced.svelte";
import { shortDecade } from "$lib/utils/period";
import { BEFORE, FIRST_DECADE } from "$lib/utils/genreFilter";
import { albumMatches, countFilters, hasFlag, listPills, readListFilters, writeListFilters, type ListFilters } from "$lib/utils/listFilters";
import { sortKey, sortLetter, comparerNaturel } from "$lib/utils/sortKey";
import { libraryStore } from "$lib/stores/library/library.store";
import { ordreAlbums } from "$lib/stores/library/albumOrder.store";
import { viewMode } from "$lib/stores/library/viewMode.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
import SearchField from "$lib/components/ui/input/SearchField.svelte";
import FilterBar from "$lib/components/library/filters/FilterBar.svelte";
import AlbumFilterPanel from "$lib/components/library/album/AlbumFilterPanel.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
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
// Les filtres vivent dans l'adresse (anciens liens compris : `?genre=`, `?annee=`,
// `?missing_cover=1`) : ils se partagent et survivent au retour depuis un album.
const filtresListe = $derived(readListFilters(page.url.searchParams));
function appliquer(f: ListFilters) {
  const url = new URL(page.url.href);
  writeListFilters(url.searchParams, f);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}
let panneau = $state(false);
const nomDecennie = (d: number) => (d === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : $t("home.decade_name", { d: shortDecade(d) }));
const pastilles = $derived(listPills(filtresListe, appliquer, $t, nomDecennie));
const sansPochette = $derived(hasFlag(filtresListe, "no_cover"));

const albums = $derived(data.albums);

// Clés calculées une fois par liste et par tri : la frappe ne fait plus que filtrer.
type Entree = { a: AlbumRow; cle: string; lettre: string; texte: string };
const TRI_FN: Record<Tri, (x: Entree, y: Entree) => number> = {
  title: (x, y) => comparerNaturel.compare(x.cle, y.cle),
  artist: (x, y) => comparerNaturel.compare(x.a.artist ?? "", y.a.artist ?? "") || comparerNaturel.compare(x.cle, y.cle),
  year: (x, y) => (y.a.year ?? 0) - (x.a.year ?? 0) || comparerNaturel.compare(x.cle, y.cle),
  added: (x, y) => String(y.a.created_at).localeCompare(String(x.a.created_at)),
};
const tries = $derived(
  albums.map((a) => ({ a, cle: sortKey(a.title), lettre: sortLetter(a.title), texte: searchFold(`${a.title} ${a.artist ?? ""} ${a.genre ?? ""}`) })).sort(TRI_FN[tri]),
);

const filtres = $derived.by(() => {
  const q = searchFold(cherche.valeur.trim());
  return tries.filter(({ a, texte }) => (!q || texte.includes(q)) && albumMatches(a, filtresListe));
});
const visibles = $derived(filtres.map((e) => e.a));

const nbFiltres = $derived(countFilters(filtresListe));
const filtresActifs = $derived(!!recherche.trim() || nbFiltres > 0);
// Le nombre du champ suit les filtres, pas la recherche.
const filtrables = $derived(nbFiltres ? albums.filter((a) => albumMatches(a, filtresListe)).length : albums.length);
function clearFilters() {
  recherche = "";
  appliquer(readListFilters(new URLSearchParams()));
}

// En-tête : mix au hasard à la place d'« Ajouter un dossier » (#86).
$effect(() => {
  const id = libraryId;
  libraryHeader.update((h) => ({ ...h, action: { cle: "genres_view.random_mix", icone: "material-symbols:shuffle-rounded", lancer: () => handleRandomMix(id) } }));
});
onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null })));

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
    <div class="@container relative z-20 shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
      <div class="flex flex-wrap items-center gap-2.5">
        <SearchField bind:value={recherche} class="order-1 w-65 @max-6xl:w-auto @max-6xl:flex-1 min-w-36"
                     placeholder={$t("albums_view.filter", { n: formatNumber(filtrables) })} clearLabel={$t("albums_view.clear_filters")} />

        <div class="order-2 @max-6xl:order-4 @max-6xl:basis-full flex flex-wrap items-center gap-2.5">
          <FilterBar bind:open={panneau} count={nbFiltres} pills={pastilles} clearable={filtresActifs} onclear={clearFilters}>
            {#snippet panel()}
              <AlbumFilterPanel {albums} filters={filtresListe} onclose={() => (panneau = false)} onapply={(f) => { appliquer(f); panneau = false; }} />
            {/snippet}
            {#snippet extra()}
              {#if sansPochette && manquantes > 0}
                <!-- Fonction du serveur : chercher d'un coup les pochettes manquantes sur Deezer. -->
                <ToolbarButton icon={recherchePochettes ? "material-symbols:progress-activity" : "material-symbols:image-search-rounded"}
                               label={$t("ui.chercher_les_pochettes")} labelClass="@max-3xl:hidden" disabled={recherchePochettes} onclick={fetchCovers} />
              {/if}
            {/snippet}
          </FilterBar>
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
          <EmptyResult message={filtresListe.year && nbFiltres === 1 && !recherche ? $t("library.year_none", { y: filtresListe.year }) : $t("albums_view.no_match")}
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
