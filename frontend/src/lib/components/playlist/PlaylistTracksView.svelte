<script lang="ts">
  // Page d'une playlist (rangée, auto, likés, récents), reprise de la 0.4 : la charpente des
  // fiches, le tableau à colonnes ou la grille de titres, la sélection, et les filtres (dans
  // l'adresse, comme les autres fiches).
  import Icon from "@iconify/svelte";
  import type { Snippet } from "svelte";
  import { page } from "$app/state";
  import { t, tc, lang } from "$lib/i18n/i18n";
  import { trackPrefs } from "$lib/stores/library/trackColumns.store";
  import { selectionStore } from "$lib/stores/library/selection.store";
  import { viewMode } from "$lib/stores/library/viewMode.store";
  import { handleTracksPlay } from "$lib/actions/library/PlayAction";
  import { shownKeys, resolveColumns, readWidths, sortTracks, type SortDir } from "$lib/config/trackColumns";
  import { listenDuration } from "$lib/utils/date";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
  import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
  import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
  import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
  import TrackColumnsButton from "$lib/components/library/track/TrackColumnsButton.svelte";
  import LibraryTrackTable from "$lib/components/library/track/LibraryTrackTable.svelte";
  import AlbumTrackRow from "$lib/components/library/album/AlbumTrackRow.svelte";
  import TrackColumns from "$lib/components/library/common/TrackColumns.svelte";
  import FilterBar from "$lib/components/library/filters/FilterBar.svelte";
  import CollectionFilterPanel from "$lib/components/library/common/CollectionFilterPanel.svelte";
  import { countFilters, listPills, NO_FILTERS } from "$lib/utils/listFilters";
  import { filterTracks, readPageFilters, writePageFilters } from "$lib/utils/pageFilters";
  import { BEFORE, FIRST_DECADE } from "$lib/utils/genreFilter";
  import { shortDecade } from "$lib/utils/period";
  import type { AlbumListRow, TrackListRow } from "$lib/types/response/library";

  let {
    title,
    kicker,
    subtitle = null,
    color,
    icon,
    tracks,
    loading = false,
    libraryId,
    actions,
    onremove,
    removeLabel,
    emptyTitle,
    emptyDesc,
  }: {
    title: string;
    kicker: string;
    /** Sous le titre : les règles d'une playlist auto, ou sa description. */
    subtitle?: string | null;
    color: string;
    icon: string;
    /** Dans l'ordre de la playlist. */
    tracks: TrackListRow[];
    loading?: boolean;
    /** La bibliothèque par défaut : ses colonnes et ses liens servent au tableau. */
    libraryId: number;
    /** Boutons ronds après lecture et mélange (modifier, épingler, supprimer…). */
    actions?: Snippet;
    onremove?: (track: TrackListRow) => void;
    removeLabel?: string;
    emptyTitle: string;
    emptyDesc: string;
  } = $props();

  // Quatre pochettes différentes pour la mosaïque, sinon la couleur et l'icône de la playlist.
  const covers = $derived([...new Set(tracks.map((x) => x.thumbnail_path).filter((c): c is string => !!c))].slice(0, 4));
  const duration = $derived(tracks.reduce((sum, x) => sum + (x.duration ?? 0), 0));
  const count = (n: number) => n.toLocaleString($lang);
  const tracksLabel = (n: number) => $tc(n, "library_head.tracks_one", "library_head.tracks_n");

  // ─── Filtres (pas d'albums ici : l'année et la pochette sont celles du titre) ───
  const SANS_ALBUMS = new Map<string, AlbumListRow>();
  const filtres = $derived(readPageFilters(page.url.searchParams, []));
  const actif = $derived(countFilters(filtres) > 0);
  const gardes = $derived(filterTracks(tracks, filtres, SANS_ALBUMS));
  let panneau = $state(false);
  const nomDecennie = (d: number) => (d === BEFORE ? $t("genres_view.before", { d: FIRST_DECADE }) : $t("home.decade_name", { d: shortDecade(d) }));
  const pastilles = $derived(listPills(filtres, (f) => writePageFilters(f), $t, nomDecennie));
  const dureeGardes = $derived(actif ? gardes.reduce((sum, x) => sum + (x.duration ?? 0), 0) : duration);

  // ─── Tri : l'ordre de la playlist d'abord ───
  let sortKey = $state<string>("order");
  let sortDir = $state<SortDir>("asc");
  const sorted = $derived(sortKey === "order" ? (sortDir === "asc" ? gardes : [...gardes].reverse()) : sortTracks(gardes, sortKey, sortDir));
  function sortBy(key: string) {
    if (sortKey === key) sortDir = sortDir === "asc" ? "desc" : "asc";
    else {
      sortKey = key;
      sortDir = "asc";
    }
  }
  const arrow = (key: string) => (sortKey === key ? (sortDir === "asc" ? "material-symbols:arrow-upward-rounded" : "material-symbols:arrow-downward-rounded") : null);

  const columns = $derived(resolveColumns(shownKeys($trackPrefs.track_columns)));
  const widths = $derived(readWidths($trackPrefs.track_column_widths));
  const grid = $derived($viewMode !== "list");
  // En grille, « tout sélectionner » suit l'ordre affiché (le tableau s'en charge lui-même).
  $effect(() => {
    if (grid) return selectionStore.setOrder(sorted.map((x) => ({ id: x.id, track: x })));
  });
</script>

{#snippet mosaic(size: string, iconSize: number)}
  <div class="relative {size} shrink-0 rounded-[14px] overflow-hidden isolate shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]"
       style="background: linear-gradient(140deg, {color}, color-mix(in oklab, {color} 45%, black))">
    {#if covers.length >= 4}
      <div class="absolute inset-0 grid grid-cols-2 grid-rows-2 gap-0.5 bg-black/20">
        {#each covers as c (c)}<CoverImg path={c} alt="" size="thumb" class="w-full h-full object-cover" />{/each}
      </div>
    {:else if covers.length > 0}
      <CoverImg path={covers[0]} alt="" size="full" class="absolute inset-0 w-full h-full object-cover" />
    {:else}
      <span class="absolute inset-0 flex items-center justify-center text-white/90"><Icon {icon} width={iconSize} /></span>
    {/if}
    <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
  </div>
{/snippet}

<div class="biblio-maquette h-full">
<DetailPage image={covers[0] ?? null} retourHref="/playlists" retourLabel={$t("playlists_view.all")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(sorted, false, libraryId)}>
  {#snippet mini()}
    {@render mosaic("w-8.5 h-8.5 rounded-[7px]!", 16)}
    <b class="truncate text-[15px] text-(--rg-tx)">{title}</b>
  {/snippet}
  {#snippet barre()}<ViewModeSwitch class="bg-(--rg-carte)/80" /><SelectionToggle />{/snippet}

  <!-- ─── En-tête ─── -->
  <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7">
    {@render mosaic("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", 64)}

    <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
      <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
        <span class="w-5 h-0.75 rounded-full" style="background: {color}"></span>{kicker}
      </div>
      <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                 {title.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" {title}>{title}</h1>
      {#if subtitle}<p class="text-[14px] leading-snug text-(--rg-mu) line-clamp-2" title={subtitle}>{subtitle}</p>{/if}

      <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
        <span><b class="font-bold text-(--rg-tx)">{count(tracks.length)}</b> {tracksLabel(tracks.length)}</span>
        {#if duration}
          <span class="text-(--rg-mu2)">·</span>
          <span>{listenDuration(duration, $t)}</span>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2.5 mt-2">
        <PlayButton label={$t("artist_view.play_all")} disabled={!gardes.length} onclick={() => handleTracksPlay(sorted, false, libraryId)} />
        <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!gardes.length} onclick={() => handleTracksPlay(gardes, true, libraryId)} />
        {#if actions}{@render actions()}{/if}
      </div>
    </div>
  </div>

  <!-- ─── Titres ─── -->
  <section class="mt-6">
    <div class="flex flex-wrap items-center gap-2.5 pt-1 pb-3.5">
      {#if tracks.length}
        <FilterBar bind:open={panneau} count={countFilters(filtres)} pills={pastilles} clearable={actif} onclear={() => writePageFilters(structuredClone(NO_FILTERS))}>
          {#snippet panel()}
            <CollectionFilterPanel albums={[]} {tracks} albumById={SANS_ALBUMS} onAlbums={false} filters={filtres}
                                   onclose={() => (panneau = false)} onapply={(f) => { writePageFilters(f); panneau = false; }} />
          {/snippet}
        </FilterBar>
      {/if}
      <span class="mr-auto text-[13px] text-(--rg-mu)"><b class="font-semibold text-(--rg-tx2)">{count(gardes.length)}</b> {tracksLabel(gardes.length)}{#if dureeGardes}{" · "}{listenDuration(dureeGardes, $t)}{/if}</span>
      <SegmentedControl variant="discret" label={$t("common.sort")} value={sortKey} onchange={sortBy}
                        options={[
                          { value: "order", label: $t("playlist_page.sort_order"), after: arrow("order") },
                          { value: "title", label: $t("artist_view.sort_title"), after: arrow("title") },
                          { value: "artist", label: $t("genre_view.sort_artist"), after: arrow("artist") },
                          { value: "album", label: $t("playlist_page.sort_album"), after: arrow("album") },
                        ]} />
      {#if !grid}<TrackColumnsButton {libraryId} avecLibelle />{/if}
    </div>

    {#if loading}
      <div class="flex justify-center py-10 text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="22" class="animate-spin" /></div>
    {:else if tracks.length === 0}
      <div class="flex flex-col items-center py-16 text-center">
        <span class="w-16 h-16 mb-4 rounded-full flex items-center justify-center" style="background: color-mix(in oklab, {color} 14%, transparent); color: {color}">
          <Icon {icon} width="30" />
        </span>
        <p class="text-[17px] font-bold text-(--rg-tx)">{emptyTitle}</p>
        <p class="mt-1.5 max-w-sm text-sm leading-relaxed text-(--rg-mu)">{emptyDesc}</p>
      </div>
    {:else if gardes.length === 0}
      <p class="py-10 text-center text-sm text-(--rg-mu)">{$t("tracks_view.no_match")}</p>
    {:else if grid}
      <TrackColumns items={sorted} key={(x) => x.id}>
        {#snippet row(track, i)}
          <AlbumTrackRow {libraryId} {track} tracks={sorted} jaquette position={i + 1} numero={i + 1}
                         sousTitre={[track.artist, track.album].filter(Boolean).join(" · ")} {onremove} {removeLabel} />
        {/snippet}
      </TrackColumns>
    {:else}
      <LibraryTrackTable {libraryId} tracks={sorted} {columns} largeurs={widths} barreHorizontale colle={60}
                         sortKey={sortKey === "order" ? null : sortKey} {sortDir} positions={sortKey === "order" && !actif}
                         onsort={(key, dir) => { sortKey = key; sortDir = dir; }} {onremove} {removeLabel} />
    {/if}
  </section>
</DetailPage>
</div>
