<script lang="ts">
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { dateToYear } from "$lib/utils/date";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import type { AlbumListRow } from "$lib/types/response/library";
  import { fitColumns, gridColumns } from "$lib/utils/grid";
  import { handleAlbumEnqueue } from "$lib/actions/library/PlayAction";

  let { libraryId, albums }: { libraryId: number; albums: AlbumListRow[] } = $props();

  // Pochettes d'au moins 180 px, autant que la place en loge : une ligne pleine (deux
  // lignes sous six colonnes).
  let largeur = $state(0);
  const colonnes = $derived(largeur < 768 ? 3 : largeur < 896 ? 4 : fitColumns(largeur, 180, 18, 6));
  const nombre = $derived(colonnes >= 6 ? colonnes : colonnes * 2);

  // Les plus récents d'abord ; `created_at` est une date ISO, l'ordre des chaînes suffit.
  const affiches = $derived(
    [...albums].sort((a, b) => (b.created_at ?? "").localeCompare(a.created_at ?? "")).slice(0, nombre),
  );
</script>

{#if affiches.length > 0}
<section class="flex flex-col gap-4">
  <div class="flex items-baseline justify-between gap-4">
    <h2 class="text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("home.recently_added")}</h2>
    <button type="button" onclick={() => goto(`/library/${libraryId}/albums`)}
            class="text-sm font-semibold text-emerald-600 dark:text-emerald-400 hover:underline cursor-pointer">
      {$t("home.see_all")}
    </button>
  </div>

  <div bind:clientWidth={largeur} class="grid gap-[18px]" style:grid-template-columns={gridColumns(colonnes)}>
    {#each affiches as album (album.id)}
      <div class="group relative min-w-0">
      <!-- `w-full` : WebKit (Safari) n'étire pas un bouton dans sa colonne, un titre long débordait. -->
      <button type="button" onclick={() => goto(`/library/${libraryId}/albums/${album.id}`)}
              class="group w-full min-w-0 overflow-hidden flex flex-col gap-2 text-left cursor-pointer">
        <div class="aspect-square rounded-[10px] overflow-hidden bg-neutral-200 dark:bg-neutral-800
                    border border-neutral-200 dark:border-[#1f2522]">
          {#if album.cover_url}
            <CoverImg path={album.cover_url} alt={album.title} size="thumb"
                      class="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105" />
          {:else}
            <div class="w-full h-full flex items-center justify-center">
              <Icon icon="lucide:disc-album" width={32} class="text-neutral-400" />
            </div>
          {/if}
        </div>
        <span class="block text-[15px] font-semibold truncate text-neutral-900 dark:text-neutral-100" title={album.title}>{album.title}</span>
        <span class="block text-[13px] -mt-1.5 truncate text-neutral-500 dark:text-[#9aa39e]">
          {[album.artist, dateToYear(album.year)].filter(Boolean).join(" · ")}
        </span>
      </button>
      <!-- ▶ au survol, posé sur la pochette (carré de la largeur de la carte), comme les autres cartes (#61). -->
      <div class="absolute inset-x-0 top-0 aspect-square pointer-events-none">
        <button type="button" onclick={() => handleAlbumEnqueue(libraryId, album.id)}
                title={$t("albums_view.play")} aria-label={`${$t("albums_view.play")} ${album.title}`}
                class="pointer-events-auto absolute right-2.5 bottom-2.5 w-11 h-11 rounded-full bg-accent-500 text-(--rg-on-g) cursor-pointer flex items-center justify-center
                     shadow-[0_8px_20px_rgba(0,0,0,0.4)] transition-all duration-200 hover:scale-105
                     opacity-0 translate-y-1.5 group-hover:opacity-100 group-hover:translate-y-0 focus-visible:opacity-100 focus-visible:translate-y-0">
          <Icon icon="mynaui:play-solid" width={20} />
        </button>
      </div>
      </div>
    {/each}
  </div>
</section>
{/if}
