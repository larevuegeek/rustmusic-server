<script lang="ts" module>
  export type TriAlbums = "year" | "title" | "artist";
</script>

<script lang="ts">
  // Bas des pages de regroupement (genre, période, compositeur) : bascule entre albums,
  // morceaux et artistes, tris, puis la liste choisie en grille ou en tableau.
  // Les morceaux arrivent déjà triés (la page en a besoin pour « Tout lire ») ; le tri
  // choisi ici remonte par `bind:tri` et `bind:sens`. `filtres` : les axes Genre / Année /
  // Qualité proposés (pas celui de la page) ; ils resserrent les trois listes à la fois.
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { selectionStore } from "$lib/stores/library/selection.store";
  import { viewMode } from "$lib/stores/library/viewMode.store";
  import { trackPrefs } from "$lib/stores/library/trackColumns.store";
  import { shownKeys, resolveColumns, readWidths, type SortDir } from "$lib/config/trackColumns";
  import ToolbarButton from "$lib/components/ui/button/ToolbarButton.svelte";
  import TextButton from "$lib/components/ui/button/TextButton.svelte";
  import FacetFilters from "$lib/components/library/common/FacetFilters.svelte";
  import { albumMatches, trackMatches, trackQuality, trackYear, genreChoices, yearChoices, qualityChoices, hasPicks, NO_PICKS,
           type Facet, type FacetPicks } from "$lib/utils/facets";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import ModeSwitch from "$lib/components/ui/input/ModeSwitch.svelte";
  import TrackColumnsButton from "$lib/components/library/track/TrackColumnsButton.svelte";
  import LibraryTrackTable from "$lib/components/library/track/LibraryTrackTable.svelte";
  import AlbumTrackRow from "$lib/components/library/album/AlbumTrackRow.svelte";
  import AlbumListItem from "$lib/components/library/album/AlbumListItem.svelte";
  import AlbumListRow from "$lib/components/library/album/AlbumListRow.svelte";
  import ArtistListItem from "$lib/components/library/artist/ArtistListItem.svelte";
  import ArtistListRow from "$lib/components/library/artist/ArtistListRow.svelte";
  import type { AlbumListRow as Album, ArtistListRow as Artist, TrackListRow } from "$lib/types/response/library";

  type Vue = { value: string; label: string; icon: string; count: number };

  let {
    libraryId,
    vue,
    vues,
    onvue,
    bascule = "segments",
    vueArtistes = "artistes",
    albums,
    triAlbums = $bindable(null),
    artistes,
    artistesDesc,
    tracks,
    tri = $bindable(),
    sens = $bindable(),
    tris,
    triDescendant = ["year"],
    sansColonne = null,
    sousTitre = (track) => [track.artist, track.album].filter(Boolean).join(" · "),
    vide,
    cle,
    filtres = [],
  }: {
    libraryId: number;
    /** Vue affichée (`albums`, `morceaux`, ou la vue des artistes). */
    vue: string;
    vues: Vue[];
    onvue: (vue: string) => void;
    /** `segments` : libellés et nombres ; `onglets` : icônes, nombres en pastille. */
    bascule?: "segments" | "onglets";
    /** Nom de la vue des artistes dans l'adresse (`artistes`, `interpretes`). */
    vueArtistes?: string;
    albums: Album[];
    /** Tri des albums proposé (genre, période) ; `null` : ordre reçu. */
    triAlbums?: TriAlbums | null;
    artistes: Artist[];
    artistesDesc: string;
    /** Morceaux triés selon `tri` et `sens`. */
    tracks: TrackListRow[];
    tri: string;
    sens: SortDir;
    tris: { value: string; label: string }[];
    /** Tris qui partent du plus grand (années, dates d'ajout). */
    triDescendant?: string[];
    /** Colonne redondante avec la page (le genre d'une page de genre). */
    sansColonne?: string | null;
    sousTitre?: (track: TrackListRow) => string;
    /** Message quand la vue est vide. */
    vide: string;
    /** Change avec l'objet de la page (genre, période, compositeur) : la pagination repart. */
    cle: string;
    /** Filtres proposés au-dessus des listes. */
    filtres?: Facet[];
  } = $props();

  // ─── Filtres : remis à zéro avec l'objet de la page ───
  let choix = $state<FacetPicks>({ ...NO_PICKS });
  $effect(() => {
    void cle;
    choix = { ...NO_PICKS };
  });
  const actif = $derived(hasPicks(choix));
  // Les choix comptent les titres de la page, sans tenir compte des autres filtres.
  const genresProposes = $derived(filtres.includes("genre") ? genreChoices(tracks) : undefined);
  const anneesProposees = $derived(filtres.includes("annee") ? yearChoices(tracks.map(trackYear)) : undefined);
  const niveauxProposes = $derived(filtres.includes("qualite") ? qualityChoices(tracks.map(trackQuality)) : undefined);

  const albumsF = $derived(actif ? albums.filter((a) => albumMatches(a, choix)) : albums);
  const tracksF = $derived(actif ? tracks.filter((x) => trackMatches(x, choix)) : tracks);
  // Un artiste reste s'il garde un titre ou un album une fois filtré.
  const artistesF = $derived.by(() => {
    if (!actif) return artistes;
    const ids = new Set<string>();
    for (const x of tracksF) if (x.artist_id) ids.add(x.artist_id);
    for (const a of albumsF) if (a.artist_id) ids.add(a.artist_id);
    return artistes.filter((a) => ids.has(a.id));
  });
  const nombres = $derived<Record<string, number>>({ albums: albumsF.length, morceaux: tracksF.length, [vueArtistes]: artistesF.length });
  const vuesF = $derived(actif ? vues.map((v) => ({ ...v, count: nombres[v.value] ?? v.count })) : vues);

  // Des milliers de titres possibles : un lot d'abord, le reste à la demande.
  const LOT = 200;
  let affiches = $state(LOT);
  $effect(() => {
    void cle;
    void vue;
    void choix;
    affiches = LOT;
  });
  const visibles = $derived(tracksF.slice(0, affiches));

  function changeSort(valeur: string) {
    if (tri === valeur) sens = sens === "asc" ? "desc" : "asc";
    else {
      tri = valeur;
      sens = triDescendant.includes(valeur) ? "desc" : "asc";
    }
  }
  const sortArrow = (valeur: string) =>
    tri === valeur ? (sens === "asc" ? "material-symbols:arrow-upward-rounded" : "material-symbols:arrow-downward-rounded") : null;

  const grille = $derived($viewMode !== "list");
  $effect(() => {
    if (vue === "morceaux" && grille) return selectionStore.setOrder(visibles.map((x) => ({ id: x.id, track: x })));
  });

  const colonnes = $derived(resolveColumns(shownKeys($trackPrefs.track_columns)).filter((c) => c.key !== sansColonne));
  const largeurs = $derived(readWidths($trackPrefs.track_column_widths));
  // Mêmes grilles que les pages Albums et Artistes (#86).
  const grilleCartes = "grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5";
  const grilleArtistes = "grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-x-5 gap-y-7";
</script>

<div class="flex flex-wrap items-center gap-2.5 pb-4 border-t border-(--rg-line) pt-5">
  {#if bascule === "onglets"}
    <ModeSwitch label={$t("period_view.explore")} value={vue} onchange={onvue} labelClass="@max-[560px]:hidden"
                options={vuesF.map((v) => ({ value: v.value, label: v.label, icon: v.icon, count: formatNumber(v.count) }))} />
  {:else}
    <SegmentedControl label={$t("period_view.explore")} value={vue} onchange={onvue}
                      options={vuesF.map((v) => ({ value: v.value, label: `${v.label} · ${formatNumber(v.count)}` }))} />
  {/if}
  {#if filtres.length}
    <FacetFilters genres={genresProposes} sansGenre years={anneesProposees} tiers={niveauxProposes}
                  genre={choix.genre} annee={choix.annee} qualite={choix.qualite}
                  onchange={(f, v) => (choix = { ...choix, [f]: v })} />
    {#if actif}
      <TextButton icon="material-symbols:filter-alt-off-outline-rounded" label={$t("albums_view.clear_filters")} labelClass="@max-3xl:hidden"
                  onclick={() => (choix = { ...NO_PICKS })} />
    {/if}
  {/if}
  <span class="flex-1"></span>
  {#if vue === "albums" && triAlbums !== null}
    <SegmentedControl variant="discret" label={$t("common.sort")} value={triAlbums} onchange={(v) => (triAlbums = v as TriAlbums)}
                      options={[
                        { value: "year", label: $t("period_view.sort_year") },
                        { value: "title", label: $t("period_view.sort_title") },
                        { value: "artist", label: $t("period_view.sort_artist") },
                      ]} />
  {:else if vue === "morceaux"}
    <SegmentedControl variant="discret" label={$t("common.sort")} value={tri} onchange={changeSort}
                      options={tris.map((o) => ({ ...o, after: sortArrow(o.value) }))} />
    {#if !grille}<TrackColumnsButton {libraryId} avecLibelle />{/if}
  {/if}
</div>

{#if vue === "albums"}
  {#if albumsF.length === 0}
    <p class="py-10 text-center text-sm text-(--rg-mu)">{actif ? $t("albums_view.no_match") : vide}</p>
  {:else if grille}
    <div class={grilleCartes}>
      {#each albumsF as a (a.id)}<AlbumListItem {libraryId} album={a} />{/each}
    </div>
  {:else}
    <div class="flex flex-col">
      {#each albumsF as a (a.id)}<AlbumListRow {libraryId} album={a} />{/each}
    </div>
  {/if}

{:else if vue === vueArtistes}
  {#if artistesF.length === 0}
    <p class="py-10 text-center text-sm text-(--rg-mu)">{actif ? $t("artists_view.no_match") : vide}</p>
  {:else}
    <p class="-mt-2 mb-4 text-[13px] text-(--rg-mu)">{artistesDesc}</p>
    {#if grille}
      <div class={grilleArtistes}>
        {#each artistesF as a (a.id)}<ArtistListItem {libraryId} artist={a} />{/each}
      </div>
    {:else}
      <div class="flex flex-col">
        {#each artistesF as a (a.id)}<ArtistListRow {libraryId} artist={a} />{/each}
      </div>
    {/if}
  {/if}

{:else}
  <section>
    {#if tracksF.length === 0}
      <p class="py-10 text-center text-sm text-(--rg-mu)">{actif ? $t("tracks_view.no_match") : vide}</p>
    {:else if grille}
      <!-- Deux colonnes lues de haut en bas, une seule quand la place manque. -->
      <div class="grid grid-cols-2 grid-flow-col gap-x-7 gap-y-0.5 grid-rows-[repeat(var(--rangs),auto)]
                  @max-[900px]:grid-cols-1 @max-[900px]:grid-flow-row @max-[900px]:grid-rows-none"
           style="--rangs: {Math.ceil(visibles.length / 2)}">
        {#each visibles as track, i (track.id)}
          <AlbumTrackRow {libraryId} {track} tracks={tracksF} jaquette position={i + 1} numero={i + 1} sousTitre={sousTitre(track)} />
        {/each}
      </div>
    {:else}
      <LibraryTrackTable {libraryId} tracks={visibles} columns={colonnes} {largeurs} barreHorizontale sortKey={tri} sortDir={sens} colle={60}
                         onsort={(valeur, dir) => { tri = valeur; sens = dir; }} />
    {/if}

    {#if tracksF.length > affiches}
      <div class="flex justify-center mt-5">
        <ToolbarButton icon="material-symbols:expand-more-rounded" label={$t("server.lib_show_more", { n: formatNumber(Math.min(LOT, tracksF.length - affiches)) })}
                       onclick={() => (affiches += LOT)} />
      </div>
    {/if}
  </section>
{/if}
