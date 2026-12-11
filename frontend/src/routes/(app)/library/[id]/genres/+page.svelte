<script lang="ts">
// Genres (0.4) : cartes ou lignes, recherche en liste (plusieurs genres), panneau Filtres
// (taille, décennies, qualité, formats, sans genre ; dans l'adresse), tri retenu, rail A–Z, et « Mix aléatoire »
// dans l'en-tête de la bibliothèque.
import { onDestroy } from "svelte";
import Icon from "@iconify/svelte";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import GenreSearch from "$lib/components/library/genre/GenreSearch.svelte";
import GenreFilterPanel from "$lib/components/library/genre/GenreFilterPanel.svelte";
import FilterBar from "$lib/components/library/filters/FilterBar.svelte";
import AlphabetNav from "$lib/components/ui/alphabet/AlphabetNav.svelte";
import GenreCard from "$lib/components/library/genre/GenreCard.svelte";
import GenreListRow from "$lib/components/library/genre/GenreListRow.svelte";
import { libraryHeader } from "$lib/stores/library/libraryHeader";
import { viewMode } from "$lib/stores/library/viewMode.store";
import { handleRandomMix } from "$lib/actions/library/PlayAction";
import { sortKey, sortLetter, comparerNaturel } from "$lib/utils/sortKey";
import { readLocal, writeLocal } from "$lib/utils/storage";
import { shortDecade } from "$lib/utils/period";
import { activeFilters, BEFORE, FIRST_DECADE, readFilters, writeFilters, type GenreFilters } from "$lib/utils/genreFilter";
import { page } from "$app/state";
import { goto } from "$app/navigation";
import type { GenreView } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const genres = $derived(data.genres);

// Artistes phares et dernière écoute : calculés par le serveur.
const artistsOf = (g: GenreView) => (g.top_artists ?? []).join(", ");

// Albums sans genre : un pseudo-genre qui mène à la vue Albums filtrée.
const sansGenre = $derived.by((): GenreView => {
  const albums = data.albums.filter((a) => !a.genre);
  return {
    name: "",
    total_albums: albums.length,
    total_tracks: albums.reduce((s, a) => s + (a.total_tracks ?? 0), 0),
    covers: albums.map((a) => a.cover_url).filter((c): c is string => !!c).slice(0, 4),
    top_artists: [],
    last_played_at: null,
  };
});

// ─── Tri (retenu d'une visite à l'autre) ───
type Tri = "tracks" | "albums" | "name" | "recent";
const TRIS: { cle: Tri; libelle: string; icone: string }[] = [
  { cle: "tracks", libelle: "genres_view.sort_tracks", icone: "material-symbols:library-music-outline-rounded" },
  { cle: "albums", libelle: "genres_view.sort_albums", icone: "material-symbols:album-outline-rounded" },
  { cle: "name", libelle: "genres_view.sort_name", icone: "material-symbols:sort-by-alpha-rounded" },
  { cle: "recent", libelle: "genres_view.sort_recent", icone: "material-symbols:history-rounded" },
];
const CLE_TRI = "genres:tri";
const triLu = readLocal(CLE_TRI, "tracks");
let tri = $state<Tri>(TRIS.some((x) => x.cle === triLu) ? (triLu as Tri) : "tracks");
$effect(() => writeLocal(CLE_TRI, tri));

// ─── Recherche et filtres ───
let recherche = $state("");
let choisis = $state<string[]>([]);
// Les filtres vivent dans l'adresse : ils survivent au retour depuis la fiche d'un genre,
// et le chargement y lit les filtres de titres pour demander les chiffres filtrés.
const filtres = $derived(readFilters(page.url.searchParams));
const voirSansGenre = $derived(page.url.searchParams.get("untagged") === "1");
function appliquer(f: GenreFilters, sans: boolean) {
  const url = new URL(page.url.href);
  writeFilters(url.searchParams, f);
  if (sans) url.searchParams.set("untagged", "1");
  else url.searchParams.delete("untagged");
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}
let panneau = $state(false);
const nbFiltres = $derived(activeFilters(filtres) + (voirSansGenre ? 1 : 0));
const filtresActifs = $derived(!!recherche.trim() || choisis.length > 0 || nbFiltres > 0);
function clearFilters() {
  recherche = "";
  choisis = [];
  appliquer({ min: 1, decades: [], tiers: [], formats: [] }, false);
}

const totalTitres = $derived(data.library.total_tracks || genres.reduce((s, g) => s + g.total_tracks, 0));

// Les filtres appliqués, en pastilles qui se retirent une à une.
const pastilles = $derived([
  ...(filtres.min > 1
    ? [{ cle: "min", label: $t("genres_view.pill_min", { n: formatNumber(filtres.min) }), retirer: () => appliquer({ ...filtres, min: 1 }, voirSansGenre) }]
    : []),
  ...filtres.decades.map((d) => ({
    cle: `d${d}`,
    label: d === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : $t("home.decade_name", { d: shortDecade(d) }),
    retirer: () => appliquer({ ...filtres, decades: filtres.decades.filter((x) => x !== d) }, voirSansGenre),
  })),
  ...filtres.tiers.map((q) => ({ cle: q, label: $t(`quality_view.tier_${q}`), retirer: () => appliquer({ ...filtres, tiers: filtres.tiers.filter((x) => x !== q) }, voirSansGenre) })),
  ...filtres.formats.map((f) => ({ cle: `f${f}`, label: f, retirer: () => appliquer({ ...filtres, formats: filtres.formats.filter((x) => x !== f) }, voirSansGenre) })),
  ...(voirSansGenre ? [{ cle: "untagged", label: $t("genres_view.untagged"), retirer: () => appliquer(filtres, false) }] : []),
]);

// Avec des filtres de titres, les genres comptés par le serveur sur les seuls titres retenus.
const base = $derived(data.filtered ?? genres);
// Le nombre du champ suit les filtres, pas la recherche.
const filtrables = $derived(base.filter((g) => g.total_tracks >= filtres.min).length);
const maxTitres = $derived(Math.max(1, ...base.map((g) => g.total_tracks)));
// La fiche d'un genre reçoit les filtres : elle applique ceux des titres, et son lien de
// retour les rend tous (taille comprise).
const suiteFiltres = $derived.by(() => {
  const q = writeFilters(new URLSearchParams(), filtres).toString();
  return q ? `?${q}` : "";
});
const lienGenre = (g: GenreView) => `/library/${libraryId}/genres/${encodeURIComponent(g.name)}${suiteFiltres}`;

const byName = (x: GenreView, y: GenreView) => comparerNaturel.compare(sortKey(x.name), sortKey(y.name));
const TRI_FN: Record<Tri, (x: GenreView, y: GenreView) => number> = {
  tracks: (x, y) => y.total_tracks - x.total_tracks || byName(x, y),
  albums: (x, y) => y.total_albums - x.total_albums || byName(x, y),
  name: byName,
  recent: (x, y) => (y.last_played_at ?? "").localeCompare(x.last_played_at ?? "") || byName(x, y),
};

const visibles = $derived.by(() => {
  if (voirSansGenre) return [];
  // Genres cochés dans la recherche : eux seuls ; sinon le texte tapé filtre, comme avant.
  const pris = new Set(choisis);
  const q = recherche.trim().toLowerCase();
  return base
    .filter((g) => (pris.size ? pris.has(g.name) : !q || `${g.name} ${artistsOf(g)}`.toLowerCase().includes(q)) && g.total_tracks >= filtres.min)
    .sort(TRI_FN[tri]);
});

// ─── En-tête : chiffres des genres, et « Mix aléatoire » ───
$effect(() => {
  const n = genres.length;
  const albums = data.library.total_albums ?? 0;
  const sans = sansGenre.total_albums;
  const titres = totalTitres;
  const id = libraryId;
  libraryHeader.update(() => ({
    action: { cle: "genres_view.random_mix", icone: "material-symbols:shuffle-rounded", lancer: () => handleRandomMix(id) },
    chiffres: [
      { n, un: "library_head.genres_one", plusieurs: "library_head.genres_n" },
      { n: albums, un: "library_head.albums_one", plusieurs: "library_head.albums_n" },
      { n: titres, un: "library_head.tracks_one", plusieurs: "library_head.tracks_n" },
      { n: sans, un: "library_head.untagged_one", plusieurs: "library_head.untagged_n" },
    ],
  }));
});
onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null, chiffres: null })));

// ─── Navigation A–Z (tri par nom seulement) ───
let defilement = $state<HTMLDivElement | null>(null);
const lettres = $derived(new Set(visibles.map((g) => sortLetter(g.name))));
const isLetterStart = (i: number) => tri === "name" && (i === 0 || sortLetter(visibles[i - 1].name) !== sortLetter(visibles[i].name));
function goToLetter(l: string) {
  defilement?.querySelector(`[data-letter="${l}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
}

const lienSansGenre = $derived(`/library/${libraryId}/albums?genre=__sans__`);
</script>


{#if genres.length === 0}
  <div class="flex flex-col items-center justify-center py-20 px-6 text-center">
    <div class="w-16 h-16 mb-5 rounded-2xl border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
      <Icon icon="material-symbols:sell-outline-rounded" width="30" />
    </div>
    <h3 class="text-base font-semibold text-(--rg-tx) mb-1.5">{$t("library.no_genre")}</h3>
    <p class="text-sm text-(--rg-mu) max-w-xs leading-relaxed">{$t("library.no_genre_desc")}</p>
  </div>

{:else}
  <div class="flex flex-col h-full">
    <!-- ─── Outils : une ligne si la place le permet ; sinon recherche + vue en haut, filtres dessous ─── -->
    <div class="@container relative z-20 shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
      <div class="flex flex-wrap items-center gap-2.5">
        <GenreSearch {genres} bind:query={recherche} bind:picked={choisis} class="order-1 w-65 @max-6xl:w-auto @max-6xl:flex-1 min-w-36"
                     placeholder={$t("genres_view.filter", { n: formatNumber(filtrables) })} />

        <div class="order-2 @max-6xl:order-4 @max-6xl:basis-full flex flex-wrap items-center gap-2.5">
          <FilterBar bind:open={panneau} count={nbFiltres} pills={pastilles} clearable={filtresActifs} onclear={clearFilters}>
            {#snippet panel()}
              <GenreFilterPanel {genres} filters={filtres} untagged={voirSansGenre} untaggedAlbums={sansGenre.total_albums}
                                onclose={() => (panneau = false)}
                                onapply={(f, sans) => { appliquer(f, sans); panneau = false; }} />
            {/snippet}
          </FilterBar>
        </div>

        <span class="order-3 flex-1 @max-6xl:hidden"></span>

        <div class="order-3 flex items-center gap-2.5">
          <MenuSelect value={tri} options={TRIS.map((x) => ({ value: x.cle, label: $t(x.libelle), icon: x.icone }))} onchange={(v) => (tri = v as Tri)} labelClass="@max-xl:hidden" menuClass="w-55" />
          <ViewModeSwitch />
          <SelectionToggle />
        </div>
      </div>
    </div>

    <!-- ─── Genres ─── -->
    <div class="flex-1 relative min-h-0">
      <div class="absolute inset-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16" bind:this={defilement}>
        {#if voirSansGenre}
          <!-- Le pseudo-genre seul : il mène aux albums sans genre. -->
          {#if $viewMode === "grid"}
            <div class="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5 pt-3">
              <GenreCard {libraryId} genre={sansGenre} nom={$t("genres_view.untagged")} lien={lienSansGenre} artistes={$t("genres_view.untagged_hint")} special />
            </div>
          {:else}
            <div class="flex flex-col pt-2">
              <GenreListRow {libraryId} genre={sansGenre} nom={$t("genres_view.untagged")} lien={lienSansGenre} artistes={$t("genres_view.untagged_hint")}
                            part={(sansGenre.total_tracks / Math.max(1, totalTitres)) * 100} barre={(sansGenre.total_tracks / maxTitres) * 100} special />
            </div>
          {/if}
        {:else if visibles.length === 0}
          <EmptyResult message={$t("genres_view.no_match")} effacerLabel={$t("genres_view.clear_filters")} oneffacer={filtresActifs ? clearFilters : null} />
        {:else if $viewMode === "grid"}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5 pt-3">
            {#each visibles as genre, i (genre.name)}
              <div class="relative min-w-0">
                {#if isLetterStart(i)}<span class="absolute -top-3 left-0 h-0 scroll-mt-4" data-letter={sortLetter(genre.name)}></span>{/if}
                <GenreCard {libraryId} {genre} lien={lienGenre(genre)} artistes={artistsOf(genre)} />
              </div>
            {/each}
          </div>
        {:else}
          <div class="flex flex-col pt-2">
            {#each visibles as genre, i (genre.name)}
              {#if isLetterStart(i)}<span class="h-0 scroll-mt-4" data-letter={sortLetter(genre.name)}></span>{/if}
              <GenreListRow {libraryId} {genre} lien={lienGenre(genre)} artistes={artistsOf(genre)}
                            part={(genre.total_tracks / Math.max(1, totalTitres)) * 100} barre={(genre.total_tracks / maxTitres) * 100} />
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
