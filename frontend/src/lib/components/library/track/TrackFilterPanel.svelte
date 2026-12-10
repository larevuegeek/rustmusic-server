<script lang="ts">
  // Panneau Filtres de l'onglet Morceaux : genres, décennies, qualité, formats, puis favoris,
  // sans pochette et sans genre. La liste arrive page par page : le serveur donne les
  // combinaisons des titres (recherche comprise), d'où les nombres de chaque choix et le
  // nombre retenu en direct.
  import { onMount, untrack } from "svelte";
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { sendJson } from "$lib/api/json";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import GenreChecklist from "$lib/components/library/filters/GenreChecklist.svelte";
  import DecadeChips from "$lib/components/library/filters/DecadeChips.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import {
    comboMatches, countKeys, genreCounts, hasFlag, NO_FILTERS, sortedByCount, sortedDecades, tierRecord, toggleIn,
    type Flag, type ListFilters,
  } from "$lib/utils/listFilters";
  import type { TrackCombo } from "$lib/types/response/library";

  let {
    libraryId,
    search = "",
    filters,
    onapply,
    onclose,
  }: {
    libraryId: number;
    /** Recherche texte en cours : les nombres ne comptent que les titres qu'elle trouve. */
    search?: string;
    filters: ListFilters;
    onapply: (f: ListFilters) => void;
    onclose: () => void;
  } = $props();

  let draft = $state<ListFilters>(untrack(() => structuredClone($state.snapshot(filters)) as ListFilters));
  let combos = $state<TrackCombo[] | null>(null);
  onMount(async () => {
    const q = new URLSearchParams();
    if (search) q.set("filter", search);
    const { result } = await sendJson<TrackCombo[]>(`/api/libraries/${libraryId}/tracks/facets?${q}`);
    combos = result?.data ?? [];
  });

  const tous = $derived(combos ?? []);
  const somme = (xs: TrackCombo[]) => xs.reduce((s, c) => s + c.tracks, 0);
  const total = $derived(somme(tous));
  const count = $derived(somme(tous.filter((c) => comboMatches(c, draft))));
  const nTitres = (n: number) => (n === 1 ? $t("filters.n_tracks_one") : $t("filters.n_tracks", { n: formatNumber(n) }));
  const flip = (flag: Flag) => (draft.flags = toggleIn(draft.flags, flag));

  const poids = (c: TrackCombo) => c.tracks;
  const genres = $derived(genreCounts(tous.map((c) => c.genre), tous.map(poids)));
  const decennies = $derived(sortedDecades(countKeys(tous, (c) => [c.decade], poids)));
  const niveaux = $derived(tierRecord(countKeys(tous, (c) => [c.tier], poids)));
  const formats = $derived(sortedByCount(countKeys(tous, (c) => [c.format], poids)));
  const favoris = $derived(somme(tous.filter((c) => c.favorite)));
  const sansPochette = $derived(somme(tous.filter((c) => c.no_cover)));
  const sansGenre = $derived(somme(tous.filter((c) => !c.genre)));
  const interrupteurs = $derived(
    [
      { flag: "favorites" as Flag, icon: "material-symbols:favorite-outline-rounded", label: $t("filters.favorites"), n: favoris },
      { flag: "no_cover" as Flag, icon: "material-symbols:hide-image-outline-rounded", label: $t("filters.no_cover"), n: sansPochette },
      { flag: "untagged" as Flag, icon: "material-symbols:label-off-outline-rounded", label: $t("genres_view.untagged"), n: sansGenre },
    ].filter((x) => x.n || hasFlag(draft, x.flag)),
  );
</script>

<FilterPanel
  summary={combos === null ? "" : $t(count === 1 ? "filters.of_tracks_one" : "filters.of_tracks", { n: formatNumber(count), total: formatNumber(total) })}
  applyLabel={count === 1 ? $t("filters.see_track_one") : $t("filters.see_tracks", { n: formatNumber(count) })}
  applyDisabled={combos === null || count === 0}
  onclear={() => (draft = structuredClone(NO_FILTERS))}
  onapply={() => onapply(draft)}
  {onclose}>
  {#if combos === null}
    <div class="flex justify-center py-10 text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="22" class="animate-spin" /></div>
  {:else}
    {#if interrupteurs.length}
      <div class="px-5 pt-3.5 grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-2">
        {#each interrupteurs as x (x.flag)}
          <ToggleCard icon={x.icon} label={x.label} desc={nTitres(x.n)} checked={hasFlag(draft, x.flag)} ontoggle={() => flip(x.flag)} />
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

    {#if decennies.length}
      <FilterSection title={$t("filters.decades")}>
        <DecadeChips items={decennies} selected={draft.decades} ontoggle={(k) => (draft.decades = toggleIn(draft.decades, k))} />
      </FilterSection>
    {/if}

    <FilterSection title={$t("filters.quality")}>
      <TierCards counts={niveaux} selected={draft.tiers} ontoggle={(k) => (draft.tiers = toggleIn(draft.tiers, k))} unit={nTitres} />
    </FilterSection>

    {#if formats.length}
      <FilterSection title={$t("filters.formats")}>
        <FormatCards items={formats} selected={draft.formats} ontoggle={(k) => (draft.formats = toggleIn(draft.formats, k))} unit={nTitres} />
      </FilterSection>
    {/if}

  {/if}
</FilterPanel>
