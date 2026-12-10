<script lang="ts">
  // Un bloc de mix de l'accueil : « Pour vous », vos mix, ou un par décennie. La page Mix les montre tous.
  import Icon from "@iconify/svelte";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { renew } from "$lib/stores/mix/mix.store";
  import { mixesForYou, decadeMixes, createdMixes } from "$lib/config/mixes";
  import { actionsMix } from "$lib/actions/mix/MixAction";
  import { gridColumns } from "$lib/utils/grid";
  import { fit, tier } from "$lib/config/homeLayout";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { isButtonShown } from "$lib/config/shownButtons";
  import MixCard from "$lib/components/mix/MixCard.svelte";
  import type { AlbumListRow, GenreMix } from "$lib/types/response/library";
  import type { Playlist } from "$lib/types/response/playlist";

  let { bloc, libraryId, genres = [], albums = [], hires = 0 }: {
    bloc: "for_you" | "custom_mixes" | "decades";
    libraryId: number; genres?: GenreMix[]; albums?: AlbumListRow[]; hires?: number;
  } = $props();

  // D'après la largeur du bloc (RustMusic 0.5.3) : étroit, cartes en ligne ; moyen, une
  // grille fixe ; large, des cartes d'au moins 210 px (Pour vous), 150 px (vos mix) ou
  // 130 px (décennies), une ligne.
  let largeur = $state(0);
  const palier = $derived(tier(largeur || 1200));
  // Apparence › Boutons affichés › Accueil : sous-titres des sections.
  const sousTitres = $derived(isButtonShown($settingsStore, "home_subtitles"));
  const nPourVous = $derived(palier <= 1 ? 4 : fit(largeur, 210, 20));
  const colonnes = $derived(
    palier === 1 ? (bloc === "decades" ? 4 : 3) : fit(largeur, bloc === "decades" ? 130 : 150, 18),
  );
  const total = $derived(palier === 0 ? (bloc === "decades" ? 6 : 4) : palier === 1 ? colonnes * 2 : colonnes);
  const specs = $derived(bloc !== "for_you" ? [] : mixesForYou(genres, hires, $t, nPourVous).slice(0, nPourVous));
  // Les mix créés sont des playlists du profil, chargées par le layout de l'application
  const perso = $derived(bloc !== "custom_mixes" ? [] : createdMixes((page.data.playlists ?? []) as Playlist[], $t).slice(0, total));
  const decennies = $derived(bloc !== "decades" ? [] : decadeMixes(albums, $t).slice(0, total));
  const rangee = $derived(bloc === "decades" ? decennies : perso);

  const lien = "shrink-0 text-sm font-semibold text-emerald-600 dark:text-emerald-400 hover:underline cursor-pointer";
</script>

{#if specs.length > 0}
<section bind:clientWidth={largeur} class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="min-w-0 truncate text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.for_you")}</h2>
    <div class="shrink-0 flex items-center gap-4">
      {#if palier >= 2 && sousTitres}
        <span class="text-sm text-neutral-500 dark:text-[#9aa39e] whitespace-nowrap">{$t("home.for_you_desc")}</span>
      {/if}
      <button type="button" onclick={() => renew(libraryId)} title={$t("home.new_mixes")}
              class="flex items-center gap-1.5 text-sm font-semibold text-emerald-600 dark:text-emerald-400
                     hover:text-emerald-500 dark:hover:text-emerald-300 cursor-pointer transition-colors">
        <Icon icon="lucide:refresh-cw" width={14} />
        {#if palier >= 1}<span class="whitespace-nowrap">{$t("home.new_mixes")}</span>{/if}
      </button>
      <a href="/library/{libraryId}/mixes" class={lien}>{$t("mix_view.all")}</a>
    </div>
  </div>

  {#if palier === 0}
    <div class="flex flex-col gap-2.5">
      {#each specs as s (s.cle)}
        <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
                 variante="horizontale" actions={actionsMix(s, libraryId)} />
      {/each}
    </div>
  {:else}
    <div class="grid {palier === 1 ? 'gap-4' : 'gap-5'}" style:grid-template-columns={gridColumns(palier === 1 ? 2 : nPourVous)}>
      {#each specs as s (s.cle)}
        <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h} actions={actionsMix(s, libraryId)} />
      {/each}
    </div>
  {/if}
</section>
{/if}

{#if rangee.length > 0}
<section bind:clientWidth={largeur} class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="min-w-0 truncate text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">
      {bloc === "decades" ? $t("home.decades") : $t("mix_view.yours")}
    </h2>
    {#if palier >= 2 && sousTitres}
      <span class="flex-1 min-w-0 truncate text-sm text-neutral-500 dark:text-[#9aa39e]">
        {bloc === "decades" ? $t("home.decades_desc") : $t("mix_view.yours_desc")}
      </span>
    {/if}
    {#if bloc === "decades"}
      <a href="/library/{libraryId}/years" class={lien}>{$t("home.all_years")}</a>
    {:else}
      <a href="/library/{libraryId}/mixes" class={lien}>{$t("mix_view.all")}</a>
    {/if}
  </div>

  {#if palier === 0}
    <div class={bloc === "decades" ? "grid grid-cols-2 gap-2.5" : "flex flex-col gap-2.5"}>
      {#each rangee as s (s.cle)}
        <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
                 variante="horizontale" actions={actionsMix(s, libraryId)} />
      {/each}
    </div>
  {:else}
    <div class="grid gap-[18px]" style:grid-template-columns={gridColumns(colonnes)}>
      {#each rangee as s (s.cle)}
        <div class="min-w-0">
          {#if bloc === "decades"}
            <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
                     variante="decennie" pre={s.pre} court={s.court} actions={actionsMix(s, libraryId)} />
          {:else}
            <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h} actions={actionsMix(s, libraryId)} />
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</section>
{/if}
