<script lang="ts">
  // Panneau Filtres des albums (vue Albums, page Années) : en tête « Sans pochette » en carte,
  // puis genres (et « Sans genre »), décennies et années, type, qualité (un album compte à chaque
  // niveau où il a des titres) et formats. Chaque choix compte tous les albums ; le nombre
  // retenu suit le brouillon en direct.
  import { untrack } from "svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { albumFormats, albumTiers } from "$lib/utils/quality";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import GenreSection from "$lib/components/library/filters/GenreSection.svelte";
  import PeriodSections from "$lib/components/library/filters/PeriodSections.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import {
    ALBUM_TYPES, albumMatches, countKeys, decadeOfYear, genreCounts, hasFlag, NO_FILTERS, sortedByCount, sortedDecades, tierRecord, toggleIn,
    type AlbumType, type Flag, type ListFilters,
  } from "$lib/utils/listFilters";
  import type { AlbumListRow } from "$lib/types/response/library";

  let {
    albums,
    filters,
    decades = true,
    flags = ["no_cover", "untagged"],
    onapply,
    onclose,
  }: {
    albums: AlbumListRow[];
    filters: ListFilters;
    /** Décennies et années (pas dans la page Années, dont c'est le sujet). */
    decades?: boolean;
    /** Interrupteurs proposés. */
    flags?: Flag[];
    onapply: (f: ListFilters) => void;
    onclose: () => void;
  } = $props();

  let draft = $state<ListFilters>(untrack(() => structuredClone($state.snapshot(filters)) as ListFilters));
  const count = $derived(albums.filter((a) => albumMatches(a, draft)).length);
  const nAlbums = (n: number) => ($tc(n, "filters.n_albums_one", "filters.n_albums", { n: formatNumber(n) }));
  const flip = (flag: Flag) => (draft.flags = toggleIn(draft.flags, flag));

  const genres = $derived(genreCounts(albums.map((a) => a.genre)));
  const decennies = $derived(sortedDecades(countKeys(albums, (a) => [decadeOfYear(a.year)])));
  const annees = $derived(countKeys(albums, (a) => [a.year && a.year >= 1000 ? a.year : null]));
  const types = $derived.by(() => {
    const n = countKeys(albums, (a) => [a.album_type]);
    return ALBUM_TYPES.map((key) => ({ key, count: n.get(key) ?? 0 })).filter((x) => x.count || draft.types.includes(x.key));
  });
  const niveaux = $derived(tierRecord(countKeys(albums, albumTiers)));
  const formats = $derived(sortedByCount(countKeys(albums, albumFormats)));
  const sansGenre = $derived(albums.filter((a) => !a.genre?.trim()).length);
  const sansPochette = $derived(albums.filter((a) => !a.cover_url).length);

  const interrupteurs = $derived([
    ...(flags.includes("no_cover") && (sansPochette || hasFlag(draft, "no_cover"))
      ? [{ flag: "no_cover" as Flag, icon: "material-symbols:hide-image-outline-rounded", label: $t("filters.no_cover"), n: sansPochette }]
      : []),
  ]);
  const sansGenreCase = $derived(
    flags.includes("untagged") && (sansGenre || hasFlag(draft, "untagged"))
      ? { count: sansGenre, checked: hasFlag(draft, "untagged"), ontoggle: () => flip("untagged") }
      : null,
  );
</script>

<FilterPanel
  summary={$tc(count, "filters.of_albums_one", "filters.of_albums", { n: formatNumber(count), total: formatNumber(albums.length) })}
  applyLabel={$tc(count, "filters.see_album_one", "filters.see_albums", { n: formatNumber(count) })}
  applyDisabled={count === 0}
  onclear={() => (draft = structuredClone(NO_FILTERS))}
  onapply={() => onapply(draft)}
  {onclose}>
  {#if interrupteurs.length}
    <div class="px-5 pt-3.5 grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-2">
      {#each interrupteurs as x (x.flag)}
        <ToggleCard icon={x.icon} label={x.label} desc={nAlbums(x.n)} checked={hasFlag(draft, x.flag)} ontoggle={() => flip(x.flag)} />
      {/each}
    </div>
  {/if}

  <GenreSection items={genres} selected={draft.genres} ontoggle={(k) => (draft.genres = toggleIn(draft.genres, k))} untagged={sansGenreCase} />

  {#if decades}
    <PeriodSections decades={decennies} years={annees} selectedDecades={draft.decades} selectedYears={draft.years}
                    onchange={(d, y) => { draft.decades = d; draft.years = y; }} />
  {/if}

  {#if types.length > 1 || draft.types.length}
    <FilterSection title={$t("filters.type")}>
      <FormatCards items={types} selected={draft.types} cols={4} label={(k) => $t(`album_view.type_${k}`)} unit={nAlbums}
                   ontoggle={(k) => (draft.types = toggleIn(draft.types, k as AlbumType))} />
    </FilterSection>
  {/if}

  <FilterSection title={$t("filters.quality")}>
    <TierCards counts={niveaux} selected={draft.tiers} ontoggle={(k) => (draft.tiers = toggleIn(draft.tiers, k))} unit={nAlbums} />
  </FilterSection>

  {#if formats.length}
    <FilterSection title={$t("filters.formats")}>
      <FormatCards items={formats} selected={draft.formats} ontoggle={(k) => (draft.formats = toggleIn(draft.formats, k))} unit={nAlbums} />
    </FilterSection>
  {/if}
</FilterPanel>
