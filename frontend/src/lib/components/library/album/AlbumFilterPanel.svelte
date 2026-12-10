<script lang="ts">
  // Panneau Filtres des albums (vue Albums, page Années) : en tête les interrupteurs (sans
  // pochette, sans genre) en cartes, puis genres en liste à cocher, décennies (et l'année venue
  // d'un lien), type, qualité de l'album (son titre le plus faible, comme l'onglet Qualité) et
  // formats. Chaque choix compte tous les albums ; le nombre retenu suit le brouillon en direct.
  import { untrack } from "svelte";
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { albumTier } from "$lib/utils/quality";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import GenreChecklist from "$lib/components/library/filters/GenreChecklist.svelte";
  import DecadeChips from "$lib/components/library/filters/DecadeChips.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import {
    ALBUM_TYPES, albumFormats, albumMatches, countKeys, decadeOfYear, genreCounts, hasFlag, NO_FILTERS, sortedByCount, sortedDecades, tierRecord, toggleIn,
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
    /** Section Décennies (pas dans la page Années, dont c'est le sujet). */
    decades?: boolean;
    /** Interrupteurs proposés. */
    flags?: Flag[];
    onapply: (f: ListFilters) => void;
    onclose: () => void;
  } = $props();

  let draft = $state<ListFilters>(untrack(() => structuredClone($state.snapshot(filters)) as ListFilters));
  const count = $derived(albums.filter((a) => albumMatches(a, draft)).length);
  const nAlbums = (n: number) => (n === 1 ? $t("filters.n_albums_one") : $t("filters.n_albums", { n: formatNumber(n) }));
  const flip = (flag: Flag) => (draft.flags = toggleIn(draft.flags, flag));

  const genres = $derived(genreCounts(albums.map((a) => a.genre)));
  const decennies = $derived(sortedDecades(countKeys(albums, (a) => [decadeOfYear(a.year)])));
  const types = $derived.by(() => {
    const n = countKeys(albums, (a) => [a.album_type]);
    return ALBUM_TYPES.map((key) => ({ key, count: n.get(key) ?? 0 })).filter((x) => x.count || draft.types.includes(x.key));
  });
  const niveaux = $derived(tierRecord(countKeys(albums, (a) => [albumTier(a).key])));
  const formats = $derived(sortedByCount(countKeys(albums, albumFormats)));
  const sansGenre = $derived(albums.filter((a) => !a.genre?.trim()).length);
  const sansPochette = $derived(albums.filter((a) => !a.cover_url).length);

  const interrupteurs = $derived([
    ...(flags.includes("no_cover") && (sansPochette || hasFlag(draft, "no_cover"))
      ? [{ flag: "no_cover" as Flag, icon: "material-symbols:hide-image-outline-rounded", label: $t("filters.no_cover"), n: sansPochette }]
      : []),
    ...(flags.includes("untagged") && (sansGenre || hasFlag(draft, "untagged"))
      ? [{ flag: "untagged" as Flag, icon: "material-symbols:label-off-outline-rounded", label: $t("genres_view.untagged"), n: sansGenre }]
      : []),
  ]);
</script>

<FilterPanel
  summary={$t(count === 1 ? "filters.of_albums_one" : "filters.of_albums", { n: formatNumber(count), total: formatNumber(albums.length) })}
  applyLabel={count === 1 ? $t("filters.see_album_one") : $t("filters.see_albums", { n: formatNumber(count) })}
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

  {#if genres.length}
    <div class={hasFlag(draft, "untagged") ? "opacity-40 pointer-events-none" : ""}>
      <FilterSection title={$t("filters.genres")} aside={draft.genres.length ? $t("filters.n_chosen", { n: draft.genres.length }) : null} accent>
        <GenreChecklist items={genres} selected={draft.genres} ontoggle={(k) => (draft.genres = toggleIn(draft.genres, k))} />
      </FilterSection>
    </div>
  {/if}

  {#if decades && (decennies.length || draft.year)}
    <FilterSection title={$t("filters.decades")}>
      <div class="flex flex-wrap gap-1.5">
        {#if draft.year}
          <!-- L'année venue d'un lien (fiche d'un album) : elle se retire ici. -->
          <button type="button" aria-pressed="true" onclick={() => (draft.year = null)}
                  class="h-7.5 px-2.5 rounded-[9px] border inline-flex items-center gap-1.5 text-[13px] font-semibold cursor-pointer bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-gtx)">
            {draft.year}<Icon icon="material-symbols:close-rounded" width="13" />
          </button>
        {/if}
        <DecadeChips items={decennies} selected={draft.decades} ontoggle={(k) => (draft.decades = toggleIn(draft.decades, k))} />
      </div>
    </FilterSection>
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
