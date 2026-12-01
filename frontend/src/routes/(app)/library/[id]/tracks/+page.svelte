<script lang="ts">
// Onglet Morceaux (0.4) : filtres appliqués par le serveur, liste chargée par lots au
// défilement (fenêtre glissante), rail A–Z sur le tri par titre, colonnes au choix.
import { onDestroy, tick } from "svelte";
import Icon from "@iconify/svelte";
import { t, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { sendJson } from "$lib/api/json";
import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
import SearchField from "$lib/components/ui/input/SearchField.svelte";
import TextButton from "$lib/components/ui/button/TextButton.svelte";
import ToolbarButton from "$lib/components/ui/button/ToolbarButton.svelte";
import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
import Menu from "$lib/components/ui/menu/Menu.svelte";
import MenuItem from "$lib/components/ui/menu/MenuItem.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
import FilterChip from "$lib/components/ui/input/FilterChip.svelte";
import AlphabetNav from "$lib/components/ui/alphabet/AlphabetNav.svelte";
import TrackColumnsButton from "$lib/components/library/track/TrackColumnsButton.svelte";
import LibraryTrackTable from "$lib/components/library/track/LibraryTrackTable.svelte";
import { selectionStore } from "$lib/stores/library/selection.store";
import { libraryHeader } from "$lib/stores/library/libraryHeader";
import { libraryStore } from "$lib/stores/library/library.store";
import { trackPrefs } from "$lib/stores/library/trackColumns.store";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import { shownKeys, resolveColumns, readWidths, resetTagCache, type SortDir } from "$lib/config/trackColumns";
import { readStored } from "$lib/utils/storage";
import type { GenreView, LetterOffset, PaginatedTracks, TrackListRow } from "$lib/types/response/library";

let { data } = $props();
const libraryId = $derived(data.library.id);

// ─── Préférences retenues : tri et densité ───
type Tri = "title" | "artist" | "album" | "rating" | "duration" | "date";
const TRIS: { cle: Tri; libelle: string; icone: string }[] = [
  { cle: "title", libelle: "tracks_view.sort_title", icone: "material-symbols:sort-by-alpha-rounded" },
  { cle: "artist", libelle: "tracks_view.sort_artist", icone: "material-symbols:person-outline-rounded" },
  { cle: "album", libelle: "tracks_view.sort_album", icone: "material-symbols:album-outline-rounded" },
  { cle: "rating", libelle: "tracks_view.sort_rating", icone: "material-symbols:star-outline-rounded" },
  { cle: "duration", libelle: "tracks_view.sort_duration", icone: "material-symbols:schedule-outline-rounded" },
  { cle: "date", libelle: "tracks_view.sort_added", icone: "material-symbols:calendar-month-outline-rounded" },
];
const pref = readStored<{ tri?: string; sens?: SortDir }>("morceaux:tri", {});
// Le tri s'applique aussi aux colonnes non listées (tags) : on garde la clé telle quelle.
let tri = $state<string>(pref.tri ?? "title");
let sens = $state<SortDir>(pref.sens ?? "asc");
let detaille = $state(readStored<string>("morceaux:densite", "compact") === "detaille");
$effect(() => {
  try {
    localStorage.setItem("morceaux:tri", JSON.stringify({ tri, sens }));
    localStorage.setItem("morceaux:densite", JSON.stringify(detaille ? "detaille" : "compact"));
  } catch {
    // Préférence perdue au rechargement, sans conséquence.
  }
});

// ─── Filtres (appliqués par le serveur : la liste arrive page par page) ───
let recherche = $state("");
let rechercheEnvoyee = $state("");
$effect(() => {
  const q = recherche.trim();
  const minuterie = setTimeout(() => (rechercheEnvoyee = q.length >= 2 ? q : ""), 300);
  return () => clearTimeout(minuterie);
});
let hiRes = $state(false);
let sansPerte = $state(false);
let favoris = $state(false);
let sansPochette = $state(false);
let genre = $state<string | null>(null);

const filtresActifs = $derived(!!recherche.trim() || hiRes || sansPerte || favoris || sansPochette || !!genre);
function clearFilters() {
  recherche = "";
  hiRes = sansPerte = favoris = sansPochette = false;
  genre = null;
}

let menuGenre = $state(false);
// Genres de la bibliothèque, chargés à la première ouverture du menu.
let genres = $state<GenreView[] | null>(null);
async function openGenres() {
  menuGenre = !menuGenre;
  if (genres === null) {
    const { result } = await sendJson<GenreView[]>(`/api/libraries/${libraryId}/genres`);
    genres = (result?.data ?? []).sort((a, b) => b.total_tracks - a.total_tracks);
  }
}

// ─── Colonnes : celles du profil, habillées pour la maquette ───
const cles = $derived(shownKeys($trackPrefs.track_columns));
// L'artiste passe sous le titre ; en détaillé, album, année et qualité passent sur la ligne d'infos.
const DANS_LE_DETAIL = new Set(["album", "quality", "year", "audio_format", "bits_per_sample", "sample_rate"]);
const colonnes = $derived(resolveColumns(cles).filter((c) => c.key !== "artist" && !(detaille && DANS_LE_DETAIL.has(c.key))));
const largeurs = $derived(readWidths($trackPrefs.track_column_widths));

// ─── Chargement page par page ───
const PAGE = 100;
// La liste chargée est une fenêtre [debut, debut + tracks.length) : la navigation A–Z la déplace.
let tracks = $state<TrackListRow[]>([]);
let debut = $state(0);
let total = $state(0);
let chargement = $state(true);
let suite = $state(false);
let defilement = $state<HTMLDivElement | null>(null);
let jeton = 0;

function filterParams(): URLSearchParams {
  const q = new URLSearchParams({ sort_dir: sens });
  if (rechercheEnvoyee) q.set("filter", rechercheEnvoyee);
  if (sansPochette) q.set("missing_cover", "true");
  if (hiRes || sansPerte) q.set("quality", hiRes ? "hires" : "lossless");
  if (favoris) q.set("favorites", "true");
  if (genre) q.set("genre", genre);
  return q;
}

async function fetchPage(offset: number, limit: number): Promise<PaginatedTracks> {
  const q = filterParams();
  q.set("sort_by", tri);
  q.set("offset", String(offset));
  q.set("limit", String(limit));
  const { result, error } = await sendJson<PaginatedTracks>(`/api/libraries/${libraryId}/tracks?${q}`);
  if (!result?.valid || !result.data) throw new Error(error ?? "tracks");
  return result.data;
}

/** Recharge une fenêtre qui commence à `depart` ; `ancre` = index absolu à amener en haut. */
async function load(depart = 0, ancre: number | null = null) {
  const moi = ++jeton;
  chargement = true;
  try {
    const r = await fetchPage(depart, PAGE);
    if (moi !== jeton) return;
    resetTagCache();
    tracks = r.tracks;
    debut = depart;
    total = r.total;
    await tick();
    if (ancre === null) defilement?.scrollTo({ top: 0 });
    else scrollToIndex(ancre);
  } catch (e) {
    console.error("[morceaux] chargement :", e);
  } finally {
    if (moi === jeton) chargement = false;
  }
}

// Au-delà, on lâche l'autre bout : le document reste léger après des milliers de titres.
const FENETRE = 500;

/** Applique `maj` sans que la première ligne visible ne bouge à l'écran. */
async function withoutJump(maj: () => void) {
  const el = defilement;
  const haut = el?.getBoundingClientRect().top ?? 0;
  const repere = el ? [...el.querySelectorAll<HTMLElement>("[data-piste]")].find((r) => r.getBoundingClientRect().bottom > haut) : undefined;
  const avant = repere?.getBoundingClientRect().top ?? 0;
  maj();
  await tick();
  if (el && repere?.isConnected) el.scrollTop += repere.getBoundingClientRect().top - avant;
}

async function loadNext() {
  const moi = jeton;
  suite = true;
  try {
    const r = await fetchPage(debut + tracks.length, PAGE);
    if (moi !== jeton) return;
    const tout = [...tracks, ...r.tracks];
    const trop = Math.max(0, tout.length - FENETRE);
    await withoutJump(() => { tracks = tout.slice(trop); debut += trop; });
  } catch (e) {
    console.error("[morceaux] suite :", e);
  } finally {
    suite = false;
  }
}

// Au-dessus de la fenêtre : on insère sans faire sauter ce qu'on regarde.
async function loadPrevious() {
  const moi = jeton;
  const depart = Math.max(0, debut - PAGE);
  suite = true;
  try {
    const r = await fetchPage(depart, debut - depart);
    if (moi !== jeton) return;
    await withoutJump(() => { tracks = [...r.tracks, ...tracks].slice(0, FENETRE); debut = depart; });
  } catch (e) {
    console.error("[morceaux] précédents :", e);
  } finally {
    suite = false;
  }
}

function handleScroll(e: Event) {
  const el = e.currentTarget as HTMLDivElement;
  if (suite || chargement) return;
  if (debut + tracks.length < total && el.scrollHeight - el.scrollTop - el.clientHeight < 400) loadNext();
  else if (debut > 0 && el.scrollTop < 400) loadPrevious();
}

// ─── Navigation A–Z : le serveur dit où commence chaque lettre dans le tri par titre ───
let lettres = $state<Map<string, number>>(new Map());
let jetonLettres = 0;
async function loadLetters() {
  // Filtres changés pendant la requête : ces positions ne valent plus.
  const moi = ++jetonLettres;
  if (tri !== "title") {
    lettres = new Map();
    return;
  }
  const { result } = await sendJson<LetterOffset[]>(`/api/libraries/${libraryId}/tracks/letters?${filterParams()}`);
  if (moi === jetonLettres) lettres = new Map((result?.data ?? []).map((x) => [x.letter, x.offset]));
}

/** Amène la ligne d'index absolu `i` en haut de la zone (sous l'en-tête collant). */
function scrollToIndex(i: number) {
  const piste = tracks[i - debut];
  if (piste) defilement?.querySelector(`[data-piste="${CSS.escape(piste.id)}"]`)?.scrollIntoView({ block: "start" });
}

function goToLetter(l: string) {
  const i = lettres.get(l);
  if (i === undefined) return;
  if (i >= debut && i < debut + tracks.length) scrollToIndex(i);
  // Un peu de contexte au-dessus : remonter d'une ligne recharge la suite sans à-coup.
  else load(Math.max(0, i - 20), i);
}

// Tout changement de bibliothèque, de tri, de filtre, ou un scan terminé, repart du début.
const scanEnCours = $derived($libraryStore.isImporting);
$effect(() => {
  void [libraryId, tri, sens, rechercheEnvoyee, hiRes, sansPerte, favoris, sansPochette, genre, scanEnCours];
  load(0);
  loadLetters();
});

function changeSort(cle: string, dir: SortDir) {
  tri = cle;
  sens = dir;
}

// « Tout lire » (en-tête) et « Aléatoire » : la liste telle qu'affichée, filtres et tri
// compris, plafonnée pour ne pas charger la file de dizaines de milliers de lignes.
const PLAFOND_LECTURE = 1000;
async function playAll(melanger = false) {
  try {
    const r = await fetchPage(0, PLAFOND_LECTURE);
    handleTracksPlay(r.tracks, melanger, libraryId);
  } catch (e) {
    console.error("[morceaux] tout lire :", e);
  }
}

// « Tout sélectionner » : toute la liste filtrée, pas seulement le lot chargé.
$effect(() => {
  const n = Math.max(total, PAGE);
  void [tri, sens, rechercheEnvoyee, hiRes, sansPerte, favoris, sansPochette, genre];
  return selectionStore.provideAll(async () => {
    const r = await fetchPage(0, Math.min(n, 1000));
    return r.tracks.map((x) => ({ id: x.id, track: x }));
  });
});

// Dans un effet (après le montage) : la page quittée a déjà remis l'en-tête à zéro.
$effect(() => {
  libraryHeader.update(() => ({ action: { cle: "library_head.play_all", icone: "material-symbols:play-arrow-rounded", lancer: () => playAll() } }));
});
onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null })));

</script>

<div class="flex flex-col h-full">
  <!-- ─── Outils : une ligne si la place le permet ; sinon recherche + vue en haut, filtres dessous ─── -->
  <div class="@container shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
    <div class="flex flex-wrap items-center gap-2.5">
      <SearchField bind:value={recherche} class="order-1 w-65 @max-6xl:w-auto @max-6xl:flex-1 min-w-36" placeholder={$t("tracks_view.search")} clearLabel={$t("tracks_view.clear_filters")} />

      <div class="order-2 @max-6xl:order-4 @max-6xl:basis-full flex flex-wrap items-center gap-2.5">
        <!-- Très étroit : l'icône seule, le libellé reste en info-bulle. -->
        <FilterChip icon="material-symbols:high-quality-outline-rounded" pressed={hiRes} title={$t("tracks_view.hires")} onclick={() => { hiRes = !hiRes; if (hiRes) sansPerte = false; }}><span class="@max-xl:hidden">{$t("tracks_view.hires")}</span></FilterChip>
        <FilterChip icon="material-symbols:graphic-eq-rounded" pressed={sansPerte} title={$t("tracks_view.lossless")} onclick={() => { sansPerte = !sansPerte; if (sansPerte) hiRes = false; }}><span class="@max-xl:hidden">{$t("tracks_view.lossless")}</span></FilterChip>
        <FilterChip icon="material-symbols:favorite-outline-rounded" pressed={favoris} title={$t("tracks_view.favorites")} onclick={() => (favoris = !favoris)}><span class="@max-xl:hidden">{$t("tracks_view.favorites")}</span></FilterChip>
        <FilterChip icon="material-symbols:hide-image-outline-rounded" pressed={sansPochette} title={$t("tracks_view.no_cover")} onclick={() => (sansPochette = !sansPochette)}><span class="@max-xl:hidden">{$t("tracks_view.no_cover")}</span></FilterChip>
        <div class="relative">
          <FilterChip icon="material-symbols:sell-outline-rounded" pressed={!!genre} menu onclick={openGenres}>
            <span class="max-w-40 truncate">{genre ?? $t("tracks_view.genre")}</span>
          </FilterChip>
          <Menu bind:open={menuGenre} align="left" class="w-60 max-h-80 overflow-y-auto scrollbar-app">
            <MenuItem actif={!genre} onclick={() => { genre = null; menuGenre = false; }}>{$t("tracks_view.all_genres")}</MenuItem>
            {#if genres === null}
              <p class="px-2.5 py-2 text-xs text-(--rg-mu)">{$t("common.loading")}</p>
            {:else}
              {#each genres as g (g.name)}
                <MenuItem actif={genre === g.name} onclick={() => { genre = g.name; menuGenre = false; }}>
                  {g.name}
                  {#snippet fin()}<span class="font-mono text-[11px] text-(--rg-mu2)">{formatNumber(g.total_tracks)}</span>{/snippet}
                </MenuItem>
              {/each}
            {/if}
          </Menu>
        </div>
        {#if filtresActifs}
          <TextButton icon="material-symbols:filter-alt-off-outline-rounded" label={$t("tracks_view.clear_filters")} labelClass="@max-3xl:hidden" onclick={clearFilters} />
        {/if}
      </div>

      <span class="order-3 flex-1 @max-6xl:hidden"></span>

      <div class="order-3 flex items-center gap-2.5">
        <MenuSelect value={tri} options={TRIS.map((x) => ({ value: x.cle, label: $t(x.libelle), icon: x.icone }))}
                    onchange={(v) => { tri = v; sens = "asc"; }} labelClass="@max-xl:hidden" menuClass="w-55"
                    label={tri.replace(/^tag:(custom:)?/, "")} icon="material-symbols:sort-rounded"
                    indicator={sens === "asc" ? "material-symbols:arrow-upward-rounded" : "material-symbols:arrow-downward-rounded"}>
          {#snippet fin(fermer)}
            <MenuItem icon="material-symbols:swap-vert-rounded" onclick={() => { sens = sens === "asc" ? "desc" : "asc"; fermer(); }}>{$t("tracks_view.reverse")}</MenuItem>
          {/snippet}
        </MenuSelect>

        <SegmentedControl variant="discret" label={$t("tracks_view.detailed")} value={detaille ? "detaille" : "compact"} onchange={(v) => (detaille = v === "detaille")}
                          options={[
                            { value: "compact", label: $t("tracks_view.compact"), icon: "material-symbols:density-small-rounded", iconOnly: true },
                            { value: "detaille", label: $t("tracks_view.detailed"), icon: "material-symbols:density-medium-rounded", iconOnly: true },
                          ]} />

        <!-- Lecture aléatoire de la liste filtrée : la vue du serveur l'offrait, on la garde. -->
        <ToolbarButton icon="material-symbols:shuffle-rounded" title={$t("player.shuffle")} disabled={!total} onclick={() => playAll(true)} />

        <TrackColumnsButton {libraryId} />

        <SelectionToggle />
      </div>
    </div>
  </div>

  <!-- ─── Morceaux, chargés au fil du défilement ─── -->
  <div class="flex-1 relative min-h-0">
    <div class="absolute inset-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16" bind:this={defilement} onscroll={handleScroll}>
      {#if chargement && tracks.length === 0}
        <div class="flex items-center justify-center py-20 text-(--rg-mu)">
          <Icon icon="material-symbols:progress-activity" width="26" class="animate-spin" />
        </div>
      {:else if tracks.length === 0}
        <EmptyResult message={$t("tracks_view.no_match")} effacerLabel={$t("tracks_view.clear_filters")} oneffacer={filtresActifs ? clearFilters : null} />
      {:else}
        {#if debut > 0 && suite}
          <div class="flex justify-center py-3 text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="20" class="animate-spin" /></div>
        {/if}
        <LibraryTrackTable {libraryId} {tracks} columns={colonnes} {largeurs} {detaille} sortKey={tri} sortDir={sens} onsort={changeSort} />
        {#if suite}
          <div class="flex justify-center py-4 text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="20" class="animate-spin" /></div>
        {/if}
        <p class="py-3 text-center text-[11px] tabular-nums text-(--rg-mu2)">
          {$t("tracks_view.loaded", { n: formatNumber(debut + tracks.length), total: formatNumber(total) })}
        </p>
      {/if}
    </div>

    {#if tri === "title" && lettres.size > 0}
      <AlphabetNav availableLetters={new Set(lettres.keys())} onletter={goToLetter} />
    {/if}
  </div>
</div>
