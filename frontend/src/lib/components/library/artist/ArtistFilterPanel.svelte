<script lang="ts">
  // Panneau Filtres de la vue Artistes : « Masquer les petits artistes » (en albums), genres,
  // décennies, qualité et formats de leurs titres, sans portrait. Un artiste est retenu si au
  // moins un de ses titres passe les filtres. Compositeurs : la taille et le portrait seuls
  // (leurs titres ne sont pas rattachés à un artiste).
  import { untrack } from "svelte";
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import SizeSlider from "$lib/components/library/filters/SizeSlider.svelte";
  import GenreChecklist from "$lib/components/library/filters/GenreChecklist.svelte";
  import DecadeChips from "$lib/components/library/filters/DecadeChips.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import {
    artistMatches, artistSizeSteps, countKeys, hasFlag, NO_FILTERS, sortedByCount, sortedDecades, tierRecord, toggleIn,
    type Flag, type ListFilters,
  } from "$lib/utils/listFilters";
  import type { ArtistCombo, ArtistFacets } from "$lib/types/response/library";

  type Row = { id?: string; name: string; total_albums: number; thumbnail_path: string | null };

  let {
    artists,
    facets,
    trackFilters = true,
    filters,
    onapply,
    onclose,
  }: {
    artists: Row[];
    /** Combinaisons de titres ; `null` tant qu'elles se chargent. */
    facets: ArtistFacets | null;
    /** Sections des titres (pas pour les compositeurs). */
    trackFilters?: boolean;
    filters: ListFilters;
    onapply: (f: ListFilters) => void;
    onclose: () => void;
  } = $props();

  let draft = $state<ListFilters>(untrack(() => structuredClone($state.snapshot(filters)) as ListFilters));
  const flip = (flag: Flag) => (draft.flags = toggleIn(draft.flags, flag));
  const nArtistes = (n: number) => (n === 1 ? $t("filters.n_artists_one") : $t("filters.n_artists", { n: formatNumber(n) }));

  const pret = $derived(!trackFilters || facets !== null);
  const combosDe = (a: Row): ArtistCombo[] => (a.id && facets?.artists[a.id]) || [];
  const avec = (a: Row) => (trackFilters && facets ? { list: combosDe(a), genres: facets.genres } : undefined);
  const count = $derived(artists.filter((a) => artistMatches(a, draft, avec(a))).length);

  // Curseur : le résumé compte les artistes que gardent les autres filtres.
  const steps = $derived(artistSizeSteps(Math.max(1, ...artists.map((a) => a.total_albums))));
  const retenus = $derived(artists.filter((a) => artistMatches(a, draft, avec(a), true)).sort((a, b) => b.total_albums - a.total_albums));
  const gardes = $derived(retenus.filter((a) => a.total_albums >= draft.min).length);
  const masques = $derived(retenus.filter((a) => a.total_albums < draft.min));
  const masquesTexte = $derived.by(() => {
    if (!masques.length) return $t("filters.none_hidden_artists");
    const list = masques.slice(0, 3).map((a) => `${a.name} (${formatNumber(a.total_albums)})`).join(", ");
    return masques.length > 3 ? $t("filters.hidden_n_more", { list, n: formatNumber(masques.length - 3) }) : $t("filters.hidden_list", { list });
  });

  // Chaque choix compte les artistes qui ont au moins un titre de ce genre, décennie…
  const genres = $derived.by(() => {
    if (!facets) return [];
    const n = countKeys(artists, (a) => combosDe(a).map((c) => c[0]));
    return [...n].map(([i, count]) => ({ key: facets.genres[i], count })).sort((a, b) => b.count - a.count || a.key.localeCompare(b.key));
  });
  const decennies = $derived(sortedDecades(countKeys(artists, (a) => combosDe(a).map((c) => c[1]))));
  const niveaux = $derived(tierRecord(countKeys(artists, (a) => combosDe(a).map((c) => c[2]))));
  const formats = $derived(sortedByCount(countKeys(artists, (a) => combosDe(a).map((c) => c[3]))));
  const sansPortrait = $derived(artists.filter((a) => !a.thumbnail_path).length);
</script>

<FilterPanel
  summary={$t(count === 1 ? "filters.of_artists_one" : "filters.of_artists", { n: formatNumber(count), total: formatNumber(artists.length) })}
  applyLabel={count === 1 ? $t("filters.see_artist_one") : $t("filters.see_artists", { n: formatNumber(count) })}
  applyDisabled={!pret || count === 0}
  onclear={() => (draft = structuredClone(NO_FILTERS))}
  onapply={() => onapply(draft)}
  {onclose}>
  {#if sansPortrait || hasFlag(draft, "no_portrait")}
    <div class="px-5 pt-3.5 grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-2">
      <ToggleCard icon="material-symbols:no-accounts-outline-rounded" label={$t("filters.no_portrait")} desc={nArtistes(sansPortrait)}
                  checked={hasFlag(draft, "no_portrait")} ontoggle={() => flip("no_portrait")} />
    </div>
  {/if}

  {#if steps.length > 1}
    <SizeSlider {steps} min={draft.min} onchange={(m) => (draft.min = m)} title={$t("filters.hide_small_artists")} aria={$t("filters.min_albums_aria")}
                keepText={(n) => $t("filters.keep_albums", { n: formatNumber(n) })} endText={(n) => $t("filters.end_albums", { n: formatNumber(n) })}>
      <div class="text-(--rg-tx2)">
        <b class="text-(--rg-tx)">{formatNumber(gardes)}</b> {$t(gardes === 1 ? "filters.kept_artist_one" : "filters.kept_artists")}{#if masques.length}
          · <b class="text-(--rg-tx)">{formatNumber(masques.length)}</b> {$t("genres_view.hidden")}{/if}
      </div>
      <div class="truncate text-(--rg-mu)" title={masquesTexte}>{masquesTexte}</div>
    </SizeSlider>
  {/if}

  {#if trackFilters}
    {#if facets === null}
      <div class="flex justify-center py-8 text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="22" class="animate-spin" /></div>
    {:else}
      {#if genres.length}
        <FilterSection title={$t("filters.genres")} aside={draft.genres.length ? $t("filters.n_chosen", { n: draft.genres.length }) : null} accent>
          <GenreChecklist items={genres} selected={draft.genres} ontoggle={(k) => (draft.genres = toggleIn(draft.genres, k))} />
        </FilterSection>
      {/if}
      {#if decennies.length}
        <FilterSection title={$t("filters.decades")}>
          <DecadeChips items={decennies} selected={draft.decades} ontoggle={(k) => (draft.decades = toggleIn(draft.decades, k))} />
        </FilterSection>
      {/if}
      <FilterSection title={$t("filters.quality")}>
        <TierCards counts={niveaux} selected={draft.tiers} ontoggle={(k) => (draft.tiers = toggleIn(draft.tiers, k))} unit={nArtistes} />
      </FilterSection>
      {#if formats.length}
        <FilterSection title={$t("filters.formats")}>
          <FormatCards items={formats} selected={draft.formats} ontoggle={(k) => (draft.formats = toggleIn(draft.formats, k))} unit={nArtistes} />
        </FilterSection>
      {/if}
    {/if}
  {/if}
</FilterPanel>
