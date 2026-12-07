<script lang="ts">
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { hue } from "$lib/utils/text";
  import { genreIcon } from "$lib/utils/genreIcon";
  import type { GenreView } from "$lib/types/response/library";
  import { gridColumns } from "$lib/utils/grid";
  import { fit, tier } from "$lib/config/homeLayout";

  let { libraryId, genres }: { libraryId: number; genres: GenreView[] } = $props();

  // D'après la largeur du bloc (RustMusic 0.5.3) : étroit, dix pastilles ; moyen, six
  // tuiles sur deux colonnes ; large, deux lignes de tuiles d'au moins 170 px.
  let largeur = $state(0);
  const palier = $derived(tier(largeur || 1200));
  const colonnes = $derived(palier === 1 ? 2 : fit(largeur, 170, 14));
  const affiches = $derived(genres.slice(0, palier === 0 ? 10 : palier === 1 ? 6 : colonnes * 2));
  const ouvrir = (nom: string) => goto(`/library/${libraryId}/genres?genre=${encodeURIComponent(nom)}`);
</script>

{#if affiches.length > 0}
<section bind:clientWidth={largeur} class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="min-w-0 truncate text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.explore_genres")}</h2>
    <button type="button" onclick={() => goto(`/library/${libraryId}/genres`)}
            class="shrink-0 text-sm font-semibold text-emerald-600 dark:text-emerald-400 hover:underline cursor-pointer">
      {$t("home.all_genres")}
    </button>
  </div>

  {#if palier === 0}
    <div class="flex flex-wrap gap-2">
      {#each affiches as g (g.name)}
        <button type="button" onclick={() => ouvrir(g.name)} style="--h: {hue(g.name)}"
                class="genre-tuile h-8.5 px-3.5 flex items-center rounded-full text-[13px] font-bold cursor-pointer">
          <span class="genre-titre whitespace-nowrap">{g.name}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="grid gap-3.5" style:grid-template-columns={gridColumns(colonnes)}>
      {#each affiches as g (g.name)}
        <!-- La vue Genres du serveur ouvre un genre par `?genre=`. -->
        <button type="button" onclick={() => ouvrir(g.name)} style="--h: {hue(g.name)}"
                class="genre-tuile group relative w-full min-w-0 h-22 flex items-start rounded-2xl overflow-hidden text-left cursor-pointer
                       transition-transform duration-300 hover:-translate-y-1">
          <!-- L'icône du genre, baignée dans la lueur du coin -->
          <Icon icon={genreIcon(g.name)} width={64} height={64} aria-hidden="true"
                class="genre-icone absolute right-2 -bottom-2 -rotate-12
                       transition-transform duration-300 group-hover:-rotate-3 group-hover:scale-110" />
          <span class="relative flex flex-col gap-1 p-3.5 pr-14 min-w-0">
            <span class="genre-titre text-[17px] font-extrabold tracking-[-0.01em] leading-tight truncate">{g.name}</span>
            <span class="genre-compte text-[12px] font-semibold">{$t("home.genre_count", { n: formatNumber(g.total_tracks) })}</span>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>
{/if}
