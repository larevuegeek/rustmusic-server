<script lang="ts">
  // Un bloc de mix de l'accueil : « Pour vous », vos mix, ou un par décennie. La page Mix les montre tous.
  import Icon from "@iconify/svelte";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { renew } from "$lib/stores/mix/mix.store";
  import { mixesForYou, decadeMixes, createdMixes } from "$lib/config/mixes";
  import { actionsMix } from "$lib/actions/mix/MixAction";
  import { fitColumns, gridColumns } from "$lib/utils/grid";
  import Carousel from "$lib/components/ui/carousel/Carousel.svelte";
  import MixCard from "$lib/components/mix/MixCard.svelte";
  import type { AlbumListRow, GenreMix } from "$lib/types/response/library";
  import type { Playlist } from "$lib/types/response/playlist";

  let { bloc, libraryId, genres = [], albums = [], hires = 0 }: {
    bloc: "for_you" | "custom_mixes" | "decades";
    libraryId: number; genres?: GenreMix[]; albums?: AlbumListRow[]; hires?: number;
  } = $props();

  // Étroit : une puis deux cartes horizontales par ligne ; large : des carrés d'au moins
  // 300 px, autant que la place en loge (quatre au moins), une seule ligne.
  let largeur = $state(0);
  const colonnes = $derived(largeur < 576 ? 1 : largeur < 896 ? 2 : fitColumns(largeur, 300, 20, 4));
  const specs = $derived(bloc !== "for_you" ? [] : mixesForYou(genres, hires, $t, Math.max(4, colonnes)));
  // Les mix créés sont des playlists du profil, chargées par le layout de l'application
  const perso = $derived(bloc !== "custom_mixes" ? [] : createdMixes((page.data.playlists ?? []) as Playlist[], $t));
  const decennies = $derived(bloc !== "decades" ? [] : decadeMixes(albums, $t));

  const lien = "shrink-0 text-sm font-semibold text-emerald-600 dark:text-emerald-400 hover:underline cursor-pointer";
</script>

{#if specs.length > 0}
<section class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.for_you")}</h2>
    <div class="flex items-center gap-4">
      <span class="hidden @3xl:inline text-sm text-neutral-500 dark:text-[#9aa39e]">{$t("home.for_you_desc")}</span>
      <button type="button" onclick={() => renew(libraryId)}
              class="flex items-center gap-1.5 text-sm font-semibold text-emerald-600 dark:text-emerald-400
                     hover:text-emerald-500 dark:hover:text-emerald-300 cursor-pointer transition-colors">
        <Icon icon="lucide:refresh-cw" width={14} /> {$t("home.new_mixes")}
      </button>
      <a href="/library/{libraryId}/mixes" class={lien}>{$t("mix_view.all")}</a>
    </div>
  </div>

  <div bind:clientWidth={largeur} class="grid gap-4 @4xl:gap-5" style:grid-template-columns={gridColumns(colonnes)}>
    {#each specs as s (s.cle)}
      <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
               variante="horizontale" actions={actionsMix(s, libraryId)} />
    {/each}
  </div>
</section>
{/if}

{#if perso.length > 0}
<section class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("mix_view.yours")}</h2>
    <span class="hidden @3xl:inline flex-1 text-sm text-neutral-500 dark:text-[#9aa39e]">{$t("mix_view.yours_desc")}</span>
    <a href="/library/{libraryId}/mixes" class={lien}>{$t("mix_view.all")}</a>
  </div>
  <Carousel axe="90px" class="gap-4 @4xl:gap-5 pt-1.5 pb-2">
    {#each perso as s (s.cle)}
      <div class="w-44 @4xl:w-48 shrink-0 snap-start">
        <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h} actions={actionsMix(s, libraryId)} />
      </div>
    {/each}
  </Carousel>
</section>
{/if}

{#if decennies.length > 0}
<section class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.decades")}</h2>
    <span class="hidden @3xl:inline flex-1 text-sm text-neutral-500 dark:text-[#9aa39e]">{$t("home.decades_desc")}</span>
    <a href="/library/{libraryId}/years" class={lien}>{$t("home.all_years")}</a>
  </div>
  <!-- Carrousel à flèches, calées au milieu des pochettes. -->
  <Carousel axe="90px" class="gap-4 @4xl:gap-5 pt-1.5 pb-2">
    {#each decennies as s (s.cle)}
      <div class="w-40 @4xl:w-44 shrink-0 snap-start">
        <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
                 variante="decennie" pre={s.pre} court={s.court} actions={actionsMix(s, libraryId)} />
      </div>
    {/each}
  </Carousel>
</section>
{/if}
