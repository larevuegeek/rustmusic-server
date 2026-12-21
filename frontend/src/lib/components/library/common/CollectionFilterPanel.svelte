<script lang="ts">
  // Panneau Filtres d'une fiche (genre, période, compositeur, mix, qualité, playlist) : comme les
  // listes, sans l'axe de la page. Compte en albums sur l'onglet Albums, en titres ailleurs.
  import { untrack } from "svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { albumFormats, albumTiers, trackQuality } from "$lib/utils/quality";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import GenreSection from "$lib/components/library/filters/GenreSection.svelte";
  import PeriodSections from "$lib/components/library/filters/PeriodSections.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import {
    albumMatches, countKeys, decadeOfYear, genreCounts, hasFlag, NO_FILTERS, sortedByCount, sortedDecades, tierRecord, toggleIn, trackMatches,
    trackHasCover, trackYearOf, type Axis, type Flag, type ListFilters,
  } from "$lib/utils/listFilters";
  import type { AlbumListRow as Album, TrackListRow } from "$lib/types/response/library";

  let {
    albums,
    tracks,
    albumById,
    onAlbums,
    axis = [],
    filters,
    onapply,
    onclose,
  }: {
    /** Albums et titres de la page, avant filtres. */
    albums: Album[];
    tracks: TrackListRow[];
    albumById: Map<string, Album>;
    onAlbums: boolean;
    axis?: Axis[];
    filters: ListFilters;
    onapply: (f: ListFilters) => void;
    onclose: () => void;
  } = $props();

  let draft = $state<ListFilters>(untrack(() => structuredClone($state.snapshot(filters)) as ListFilters));
  const albumOf = (x: TrackListRow) => (x.album_id ? albumById.get(x.album_id) : undefined);
  const count = $derived(onAlbums ? albums.filter((a) => albumMatches(a, draft)).length : tracks.filter((x) => trackMatches(x, draft, albumOf(x))).length);
  const total = $derived(onAlbums ? albums.length : tracks.length);
  const unit = (n: number) =>
    onAlbums ? ($tc(n, "filters.n_albums_one", "filters.n_albums", { n: formatNumber(n) })) : $tc(n, "filters.n_tracks_one", "filters.n_tracks", { n: formatNumber(n) });
  const flip = (flag: Flag) => (draft.flags = toggleIn(draft.flags, flag));

  // Les clés de chaque élément, selon l'onglet.
  type Cles = { genre: string | null; year: number | null; tiers: string[]; formats: string[] };
  const cles = $derived<Cles[]>(
    onAlbums
      ? albums.map((a) => ({ genre: a.genre, year: a.year, tiers: albumTiers(a), formats: albumFormats(a) }))
      : tracks.map((x) => ({
          genre: x.genre,
          year: trackYearOf(x, albumOf(x)),
          tiers: [trackQuality(x)],
          formats: x.audio_format ? [x.audio_format.toUpperCase()] : [],
        })),
  );
  const genres = $derived(axis.includes("genre") ? [] : genreCounts(cles.map((c) => c.genre)));
  const sansGenre = $derived(axis.includes("genre") ? 0 : cles.filter((c) => !c.genre?.trim()).length);
  const decennies = $derived(axis.includes("period") ? [] : sortedDecades(countKeys(cles, (c) => [decadeOfYear(c.year)])));
  const annees = $derived(axis.includes("period") ? new Map<number, number>() : countKeys(cles, (c) => [c.year && c.year >= 1000 ? c.year : null]));
  const niveaux = $derived(tierRecord(countKeys(cles, (c) => c.tiers)));
  const formats = $derived(axis.includes("quality") ? [] : sortedByCount(countKeys(cles, (c) => c.formats)));

  // Tous favoris (Titres aimés) : l'interrupteur ne servirait à rien.
  const favoris = $derived.by(() => {
    const n = onAlbums ? 0 : tracks.filter((x) => x.favorite).length;
    return n < tracks.length ? n : 0;
  });
  const sansPochette = $derived(onAlbums ? albums.filter((a) => !a.cover_url).length : tracks.filter((x) => !trackHasCover(x, albumOf(x))).length);
  const interrupteurs = $derived(
    [
      { flag: "favorites" as Flag, icon: "material-symbols:favorite-outline-rounded", label: $t("filters.favorites"), n: favoris },
      { flag: "no_cover" as Flag, icon: "material-symbols:hide-image-outline-rounded", label: $t("filters.no_cover"), n: sansPochette },
    ].filter((x) => x.n || hasFlag(draft, x.flag)),
  );
</script>

<FilterPanel
  summary={onAlbums
    ? $tc(count, "filters.of_albums_one", "filters.of_albums", { n: formatNumber(count), total: formatNumber(total) })
    : $tc(count, "filters.of_tracks_one", "filters.of_tracks", { n: formatNumber(count), total: formatNumber(total) })}
  applyLabel={onAlbums
    ? $tc(count, "filters.see_album_one", "filters.see_albums", { n: formatNumber(count) })
    : $tc(count, "filters.see_track_one", "filters.see_tracks", { n: formatNumber(count) })}
  applyDisabled={count === 0}
  onclear={() => (draft = structuredClone(NO_FILTERS))}
  onapply={() => onapply(draft)}
  {onclose}>
  {#if interrupteurs.length}
    <div class="px-5 pt-3.5 grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-2">
      {#each interrupteurs as x (x.flag)}
        <ToggleCard icon={x.icon} label={x.label} desc={unit(x.n)} checked={hasFlag(draft, x.flag)} ontoggle={() => flip(x.flag)} />
      {/each}
    </div>
  {/if}

  {#if !axis.includes("genre")}
    <GenreSection items={genres} selected={draft.genres} ontoggle={(k) => (draft.genres = toggleIn(draft.genres, k))}
                  untagged={sansGenre || hasFlag(draft, "untagged") ? { count: sansGenre, checked: hasFlag(draft, "untagged"), ontoggle: () => flip("untagged") } : null} />
  {/if}

  {#if !axis.includes("period")}
    <PeriodSections decades={decennies} years={annees} selectedDecades={draft.decades} selectedYears={draft.years}
                    onchange={(d, y) => { draft.decades = d; draft.years = y; }} />
  {/if}

  {#if !axis.includes("quality")}
    <FilterSection title={$t("filters.quality")}>
      <TierCards counts={niveaux} selected={draft.tiers} ontoggle={(k) => (draft.tiers = toggleIn(draft.tiers, k))} {unit} />
    </FilterSection>

    {#if formats.length}
      <FilterSection title={$t("filters.formats")}>
        <FormatCards items={formats} selected={draft.formats} ontoggle={(k) => (draft.formats = toggleIn(draft.formats, k))} {unit} />
      </FilterSection>
    {/if}
  {/if}
</FilterPanel>
