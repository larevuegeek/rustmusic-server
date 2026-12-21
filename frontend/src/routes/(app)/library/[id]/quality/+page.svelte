<script lang="ts">
// Qualité : les albums rangés selon la qualité audio de leurs fichiers, avec les mêmes
// règles que le client de bureau (lib/utils/quality). Une section par niveau, du meilleur
// au moins bon : la tuile du niveau, puis une tuile par groupe (résolution, fréquence DSD,
// format et débit). En liste : un bloc par niveau et une puce par groupe. Une tuile ou une
// puce ouvre la fiche du niveau (ou du groupe) : ses chiffres, ses albums, ses titres.
import { onDestroy } from "svelte";
import Icon from "@iconify/svelte";
import { t, tc } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { libraryHeader } from "$lib/stores/library/libraryHeader";
import { viewMode } from "$lib/stores/library/viewMode.store";
import { handleAlbumsMix, handleRandomMix } from "$lib/actions/library/PlayAction";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import QualityCard from "$lib/components/library/quality/QualityCard.svelte";
import { qualityLevels, soundsOf, tierAccent, tierDot, tracksOf, type QualityTierKey } from "$lib/utils/quality";

let { data } = $props();

const libraryId = $derived(data.library.id);
const albums = $derived(data.albums);
const niveaux = $derived(qualityLevels(albums, $t("quality_view.no_format")));

// Un niveau seul (pastille), ou tous. Remis à zéro avec la bibliothèque.
let seul = $state<QualityTierKey | null>(null);
$effect(() => {
  void libraryId;
  seul = null;
});
const affiches = $derived(seul ? niveaux.filter((n) => n.tier.key === seul) : niveaux);

const nomNiveau = (k: QualityTierKey) => $t(`quality_view.tier_${k}`);
const lienAlbums = (k: QualityTierKey, groupe: string | null = null) =>
  `/library/${libraryId}/quality/${k}${groupe == null ? "" : `?group=${encodeURIComponent(groupe)}`}`;
const surTitreGroupe = (k: QualityTierKey) =>
  $t(k === "dsd" ? "quality_view.kicker_rate" : k === "hires" ? "quality_view.kicker_resolution" : "quality_view.kicker_format");
const plural = (n: number, un: string, n_: string) => $tc(n, un, n_);

// ─── En-tête : chiffres et mix au hasard ───
$effect(() => {
  const inconnus = niveaux.find((n) => n.tier.key === "unknown")?.albums.length ?? 0;
  const n = niveaux.length;
  const classes = albums.length - inconnus;
  const id = libraryId;
  libraryHeader.update(() => ({
    action: { cle: "genres_view.random_mix", icone: "material-symbols:shuffle-rounded", lancer: () => handleRandomMix(id) },
    chiffres: [
      { n, un: "library_head.levels_one", plusieurs: "library_head.levels_n" },
      { n: classes, un: "library_head.albums_one", plusieurs: "library_head.albums_n" },
      { n: inconnus, un: "library_head.no_quality_one", plusieurs: "library_head.no_quality_n" },
    ],
  }));
});
onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null, chiffres: null })));

const puce = "h-8 px-3 inline-flex items-center gap-1.5 rounded-full border text-[13px] font-semibold transition-colors cursor-pointer";
const grille = "grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-5 gap-y-6.5";
</script>

{#if niveaux.length === 0}
  <div class="flex flex-col items-center justify-center py-20 px-6 text-center">
    <div class="w-16 h-16 mb-5 rounded-2xl border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
      <Icon icon="material-symbols:high-quality-outline-rounded" width="30" />
    </div>
    <h3 class="text-base font-semibold text-(--rg-tx) mb-1.5">{$t("quality_view.empty")}</h3>
    <p class="text-sm text-(--rg-mu) max-w-xs leading-relaxed">{$t("quality_view.empty_desc")}</p>
  </div>

{:else}
  <div class="flex flex-col h-full">
    <!-- ─── Outils : un niveau seul, grille ou liste ─── -->
    <div class="@container shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
      <div class="flex flex-wrap items-center gap-2.5">
        <nav class="flex flex-wrap items-center gap-1.5" aria-label={$t("quality_view.jump")}>
          {#each niveaux as niveau (niveau.tier.key)}
            {@const actif = seul === niveau.tier.key}
            <button
              type="button"
              class="{puce} {actif
                ? 'border-(--rg-gbd) bg-(--rg-gbg) text-(--rg-gtx)'
                : 'border-(--rg-bd) bg-(--rg-creux) text-(--rg-tx2) hover:border-(--rg-bd2) hover:text-(--rg-tx)'}"
              aria-pressed={actif}
              onclick={() => (seul = actif ? null : niveau.tier.key)}
            >
              <span class="w-2 h-2 rounded-full" style="background: {tierDot(niveau.tier)}"></span>{nomNiveau(niveau.tier.key)}
            </button>
          {/each}
        </nav>
        <span class="flex-1"></span>
        <ViewModeSwitch />
      </div>
    </div>

    <div class="flex-1 relative min-h-0">
      <div class="absolute inset-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16">
        {#if $viewMode === "grid"}
          <!-- ─── Grille : une section par niveau ─── -->
          {#each affiches as niveau (niveau.tier.key)}
            {@const k = niveau.tier.key}
            <section class="pt-5 pb-8 border-b border-(--rg-line) last:border-b-0">
              <div class={grille}>
                <QualityCard {libraryId} tier={niveau.tier} kicker={$t("quality_view.kicker_tier")} title={nomNiveau(k)}
                             albums={niveau.albums} mixed={niveau.mixed} href={lienAlbums(k)} />
                {#each niveau.groups as groupe (groupe.label)}
                  <QualityCard {libraryId} tier={niveau.tier} group={groupe.label} kicker={surTitreGroupe(k)} title={groupe.label}
                               albums={groupe.albums} href={lienAlbums(k, groupe.label)} />
                {/each}
              </div>
            </section>
          {/each}
        {:else}
          <!-- ─── Liste : un bloc par niveau, une puce par groupe ─── -->
          <div class="flex flex-col pt-2">
            {#each affiches as niveau (niveau.tier.key)}
              {@const k = niveau.tier.key}
              {@const pick = { tier: k, group: null }}
              {@const titres = tracksOf(niveau.albums, pick, $t("quality_view.no_format"))}
              <section class="py-5 border-b border-(--rg-line) last:border-b-0" style="--gc: {tierAccent(niveau.tier)}; --h: {niveau.tier.hue}; --c: {niveau.tier.chroma}">
                <div class="flex flex-wrap items-center gap-x-4 gap-y-3">
                  <a href={lienAlbums(k)}
                     class="shrink-0 w-14 h-14 flex items-center justify-center rounded-2xl text-base font-extrabold tracking-tight
                            bg-[oklch(0.93_calc(0.04*var(--c))_var(--h))] text-[oklch(0.55_calc(0.16*var(--c))_var(--h))]
                            dark:bg-[oklch(0.3_calc(0.08*var(--c))_var(--h))] dark:text-[oklch(0.8_calc(0.14*var(--c))_var(--h))]">
                    {niveau.tier.badge}
                  </a>
                  <div class="min-w-0">
                    <h2 class="text-[22px] leading-tight font-extrabold tracking-[-0.01em] text-(--rg-tx)"><a href={lienAlbums(k)} class="hover:underline">{nomNiveau(k)}</a></h2>
                    <p class="text-[13px] text-(--rg-mu)">
                      <b class="font-semibold text-(--rg-tx2)">{formatNumber(niveau.albums.length)}</b> {plural(niveau.albums.length, "library_head.albums_one", "library_head.albums_n")}
                      · <b class="font-semibold text-(--rg-tx2)">{formatNumber(titres)}</b> {plural(titres, "library_head.tracks_one", "library_head.tracks_n")}
                      · {$t(`quality_view.rule_${k}`)}
                    </p>
                  </div>
                  <span class="flex-1"></span>
                  <button type="button"
                          class="h-10 pl-3.5 pr-4.5 inline-flex items-center gap-2 rounded-full cursor-pointer text-sm font-bold bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition"
                          onclick={() => handleAlbumsMix(libraryId, niveau.albums.map((a) => a.id), soundsOf(niveau.albums, pick, $t("quality_view.no_format")))}>
                    <Icon icon="material-symbols:play-arrow-rounded" width="22" />{$t("quality_view.mix", { name: nomNiveau(k) })}
                  </button>
                </div>
                <div class="mt-4 flex flex-wrap gap-1.5">
                  {#each niveau.groups as groupe (groupe.label)}
                    <a href={lienAlbums(k, groupe.label)}
                       class="{puce} border-(--rg-bd) bg-(--rg-creux) text-(--rg-tx2) hover:border-(--gc) hover:text-(--rg-tx)">
                      {groupe.label}<span class="font-mono text-[11px] text-(--rg-mu2)">{formatNumber(groupe.albums.length)}</span>
                    </a>
                  {/each}
                </div>
              </section>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
