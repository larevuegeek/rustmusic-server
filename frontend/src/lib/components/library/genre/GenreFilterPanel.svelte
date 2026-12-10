<script lang="ts">
  // Panneau Filtres de la page Genres : un curseur masque les petits genres (et dit lesquels),
  // puis décennies, qualité et formats se cochent ; le nombre de genres retenus se met à jour
  // en direct, le bouton vert applique. Briques communes : components/library/filters.
  import { untrack } from "svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import FilterPanel from "$lib/components/library/filters/FilterPanel.svelte";
  import FilterSection from "$lib/components/library/filters/FilterSection.svelte";
  import SizeSlider from "$lib/components/library/filters/SizeSlider.svelte";
  import DecadeChips from "$lib/components/library/filters/DecadeChips.svelte";
  import TierCards from "$lib/components/library/filters/TierCards.svelte";
  import FormatCards from "$lib/components/library/filters/FormatCards.svelte";
  import ToggleCard from "$lib/components/library/filters/ToggleCard.svelte";
  import { decadeColumns, formatCounts, keptTracks, matchesFilters, sizeSteps, tierCounts, type GenreFilters } from "$lib/utils/genreFilter";
  import { toggleIn } from "$lib/utils/listFilters";
  import type { GenreView } from "$lib/types/response/library";

  let {
    genres,
    filters,
    untagged,
    untaggedAlbums,
    onapply,
    onclose,
  }: {
    genres: GenreView[];
    filters: GenreFilters;
    untagged: boolean;
    untaggedAlbums: number;
    onapply: (f: GenreFilters, untagged: boolean) => void;
    onclose: () => void;
  } = $props();

  // Brouillon : rien ne change dans la page avant « Voir ».
  let draft = $state<GenreFilters>(untrack(() => ({ ...filters, decades: [...filters.decades], tiers: [...filters.tiers], formats: [...filters.formats] })));
  let sansGenre = $state(untrack(() => untagged));

  const count = $derived(genres.filter((g) => matchesFilters(g, draft)).length);

  const tries = $derived([...genres].sort((a, b) => b.total_tracks - a.total_tracks));
  const steps = $derived(sizeSteps(tries[0]?.total_tracks ?? 1));
  // Le résumé compte les titres que gardent les autres filtres : avec « Années 60 », un genre
  // est petit s'il a peu de titres des années 60.
  const retenus = $derived(
    tries.map((g) => ({ name: g.name, n: keptTracks(g, draft) })).filter((g) => g.n > 0).sort((a, b) => b.n - a.n),
  );
  const gardes = $derived(retenus.filter((g) => g.n >= draft.min).length);
  const masques = $derived(retenus.filter((g) => g.n < draft.min));
  const masquesTexte = $derived.by(() => {
    if (!masques.length) return $t("genres_view.none_hidden");
    const list = masques.slice(0, 3).map((g) => `${g.name} (${formatNumber(g.n)})`).join(", ");
    return masques.length > 3 ? $t("genres_view.hidden_more", { list, n: formatNumber(masques.length - 3) }) : $t("genres_view.hidden_list", { list });
  });

  const decennies = $derived(decadeColumns(genres));
  const formats = $derived(formatCounts(genres));
  const nGenres = (n: number) => (n === 1 ? $t("genres_view.n_genres_one") : $t("genres_view.n_genres", { n: formatNumber(n) }));
</script>

<FilterPanel
  summary={sansGenre ? $t("genres_view.untagged") : `${formatNumber(count)} ${$t(count === 1 ? "genres_view.of_total_one" : "genres_view.of_total", { total: formatNumber(genres.length) })}`}
  applyLabel={sansGenre ? $t("genres_view.see_untagged") : count === 1 ? $t("genres_view.see_one") : $t("genres_view.see_n", { n: formatNumber(count) })}
  applyDisabled={!sansGenre && count === 0}
  onclear={() => { draft = { min: 1, decades: [], tiers: [], formats: [] }; sansGenre = false; }}
  onapply={() => onapply(draft, sansGenre)}
  {onclose}>
  {#if untaggedAlbums > 0}
    <!-- Comme les autres listes : les interrupteurs en cartes, en tête. -->
    <div class="px-5 pt-3.5 grid grid-cols-[repeat(auto-fit,minmax(200px,1fr))] gap-2">
      <ToggleCard icon="material-symbols:label-off-outline-rounded" label={$t("genres_view.untagged_only")}
                  desc={$t("genres_view.untagged_only_desc", { n: formatNumber(untaggedAlbums) })} checked={sansGenre} ontoggle={() => (sansGenre = !sansGenre)} />
    </div>
  {/if}

  <div class={sansGenre ? "opacity-40 pointer-events-none" : ""} aria-disabled={sansGenre}>
    <SizeSlider {steps} min={draft.min} onchange={(m) => (draft.min = m)} title={$t("genres_view.hide_small")} aria={$t("genres_view.min_aria")}
                keepText={(n) => $t("genres_view.min_keep", { n: formatNumber(n) })} endText={(n) => $t("genres_view.min_end", { n: formatNumber(n) })}>
      <div class="text-(--rg-tx2)">
        <b class="text-(--rg-tx)">{formatNumber(gardes)}</b> {$t(gardes === 1 ? "genres_view.kept_one" : "genres_view.kept")}{#if masques.length}
          · <b class="text-(--rg-tx)">{formatNumber(masques.length)}</b> {$t("genres_view.hidden")}{/if}
      </div>
      <div class="truncate text-(--rg-mu)" title={masquesTexte}>{masquesTexte}</div>
    </SizeSlider>

    {#if decennies.length}
      <FilterSection title={$t("genres_view.decades")}>
        <DecadeChips items={decennies} selected={draft.decades} ontoggle={(k) => (draft.decades = toggleIn(draft.decades, k))} />
      </FilterSection>
    {/if}

    <FilterSection title={$t("genres_view.quality")}>
      <TierCards counts={tierCounts(genres)} selected={draft.tiers} ontoggle={(k) => (draft.tiers = toggleIn(draft.tiers, k))} unit={nGenres} />
    </FilterSection>

    {#if formats.length}
      <FilterSection title={$t("genres_view.formats")}>
        <FormatCards items={formats} selected={draft.formats} ontoggle={(k) => (draft.formats = toggleIn(draft.formats, k))} unit={nGenres} />
      </FilterSection>
    {/if}
  </div>
</FilterPanel>
