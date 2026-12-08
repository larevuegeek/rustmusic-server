<script lang="ts">
  // Trio de filtres Genre / Année / Qualité, le même dans Albums, Morceaux et les fiches.
  // Le menu Année range les années sous leur décennie, qu'on peut aussi choisir entière.
  // Un axe sans choix (`undefined`) n'est pas affiché ; `null` : choix en cours de chargement.
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { shortDecade } from "$lib/utils/period";
  import { tierByKey, tierAccent, type QualityTierKey } from "$lib/utils/quality";
  import { NO_GENRE, decadePick, yearRange, type Facet, type YearGroup } from "$lib/utils/facets";
  import FilterChip from "$lib/components/ui/input/FilterChip.svelte";
  import Menu from "$lib/components/ui/menu/Menu.svelte";
  import MenuItem from "$lib/components/ui/menu/MenuItem.svelte";

  let {
    genres = undefined,
    sansGenre = false,
    years = undefined,
    tiers = undefined,
    genre,
    annee,
    qualite,
    qualiteLabel = null,
    nombresAnnees = true,
    onchange,
    onopen,
  }: {
    genres?: [string, number][] | null;
    /** Propose « Sans genre ». */
    sansGenre?: boolean;
    years?: YearGroup[] | null;
    /** Niveaux présents ; un nombre `null` n'est pas affiché. */
    tiers?: [QualityTierKey, number | null][] | null;
    genre: string | null;
    /** `1991` ou une décennie `1990s`. */
    annee: string | null;
    qualite: QualityTierKey | null;
    /** Libellé du choix de qualité s'il est plus précis que le niveau (« Hi-Res · 24/96 »). */
    qualiteLabel?: string | null;
    /** Nombres du menu Année ; non quand ils ne comptent pas la même chose que la liste. */
    nombresAnnees?: boolean;
    onchange: (facet: Facet, value: string | null) => void;
    /** Premier clic sur un axe : de quoi charger ses choix. */
    onopen?: (facet: Facet) => void;
  } = $props();

  let ouvert = $state<Record<Facet, boolean>>({ genre: false, annee: false, qualite: false });

  function toggle(f: Facet) {
    const avant = ouvert[f];
    ouvert = { genre: false, annee: false, qualite: false };
    ouvert[f] = !avant;
    if (!avant) onopen?.(f);
  }
  function pick(f: Facet, v: string | null) {
    ouvert[f] = false;
    onchange(f, v);
  }

  const decade = (d: number) => $t("home.decade_name", { d: shortDecade(d) });
  const plage = $derived(yearRange(annee));
  const nombre = (n: number | null) => (n == null ? "" : formatNumber(n));
</script>

{#snippet compte(n: number | null)}
  {#if n != null}<span class="font-mono text-[11px] text-(--rg-mu2)">{nombre(n)}</span>{/if}
{/snippet}

{#snippet chargement()}
  <p class="px-2.5 py-2 text-xs text-(--rg-mu)">{$t("common.loading")}</p>
{/snippet}

{#if genres !== undefined && (genres === null || genres.length > 0 || genre)}
  <div class="relative">
    <FilterChip icon="material-symbols:sell-outline-rounded" pressed={!!genre} menu onclick={() => toggle("genre")}>
      <span class="max-w-40 truncate">{genre === NO_GENRE ? $t("facets.untagged") : (genre ?? $t("facets.genre"))}</span>
    </FilterChip>
    <Menu bind:open={ouvert.genre} align="left" class="w-60 max-h-80 overflow-y-auto scrollbar-app">
      <MenuItem actif={!genre} onclick={() => pick("genre", null)}>{$t("facets.all_genres")}</MenuItem>
      {#if sansGenre}
        <MenuItem actif={genre === NO_GENRE} onclick={() => pick("genre", NO_GENRE)}>{$t("facets.untagged")}</MenuItem>
      {/if}
      {#if genres === null}
        {@render chargement()}
      {:else}
        {#each genres as [g, n] (g)}
          <MenuItem actif={genre?.toLowerCase() === g.toLowerCase()} onclick={() => pick("genre", g)}>
            {g}
            {#snippet fin()}{@render compte(n)}{/snippet}
          </MenuItem>
        {/each}
      {/if}
    </Menu>
  </div>
{/if}

{#if years !== undefined && (years === null || years.length > 0 || annee)}
  <div class="relative">
    <FilterChip icon="material-symbols:calendar-month-outline-rounded" pressed={!!plage} menu onclick={() => toggle("annee")}>
      <span class="tabular-nums">{plage ? (plage.decade ? decade(plage.from) : plage.from) : $t("facets.year")}</span>
    </FilterChip>
    <Menu bind:open={ouvert.annee} align="left" class="w-56 max-h-96 overflow-y-auto scrollbar-app">
      <MenuItem actif={!plage} onclick={() => pick("annee", null)}>{$t("facets.all_years")}</MenuItem>
      {#if years === null}
        {@render chargement()}
      {:else}
        {#each years as g (g.decade)}
          <!-- La décennie entière, puis ses années en retrait. -->
          <div class="mt-1 pt-1 border-t border-(--rg-line) font-semibold">
            <MenuItem actif={annee === decadePick(g.decade)} onclick={() => pick("annee", decadePick(g.decade))}>
              {decade(g.decade)}
              {#snippet fin()}{@render compte(nombresAnnees ? g.n : null)}{/snippet}
            </MenuItem>
          </div>
          {#each g.years as [y, n] (y)}
            <div class="pl-4">
              <MenuItem actif={annee === String(y)} onclick={() => pick("annee", String(y))}>
                <span class="tabular-nums">{y}</span>
                {#snippet fin()}{@render compte(nombresAnnees ? n : null)}{/snippet}
              </MenuItem>
            </div>
          {/each}
        {/each}
      {/if}
    </Menu>
  </div>
{/if}

{#if tiers !== undefined && (tiers === null || tiers.length > 0 || qualite)}
  <div class="relative">
    <FilterChip icon="material-symbols:high-quality-outline-rounded" pressed={!!qualite} menu onclick={() => toggle("qualite")}>
      <span class="max-w-48 truncate">{qualiteLabel ?? (qualite ? $t(`quality_view.tier_${qualite}`) : $t("facets.quality"))}</span>
    </FilterChip>
    <Menu bind:open={ouvert.qualite} align="left" class="w-56 max-h-80 overflow-y-auto scrollbar-app">
      <MenuItem actif={!qualite} onclick={() => pick("qualite", null)}>{$t("facets.all_qualities")}</MenuItem>
      {#if tiers === null}
        {@render chargement()}
      {:else}
        {#each tiers as [k, n] (k)}
          {@const niveau = tierByKey(k)}
          <MenuItem actif={qualite === k} onclick={() => pick("qualite", k)}>
            <span class="inline-flex items-center gap-2">
              <span class="w-2 h-2 rounded-full shrink-0" style="background: {niveau ? tierAccent(niveau) : 'var(--rg-mu2)'}"></span>
              {$t(`quality_view.tier_${k}`)}
            </span>
            {#snippet fin()}{@render compte(n)}{/snippet}
          </MenuItem>
        {/each}
      {/if}
    </Menu>
  </div>
{/if}
