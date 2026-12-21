<script lang="ts">
  // Une liste trouvée sur le disque : sa case, sa mosaïque et la part de ses titres retrouvés.
  import Icon from "@iconify/svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import CoverMosaic from "$lib/components/ui/image/CoverMosaic.svelte";
  import type { FoundList } from "$lib/types/response/playlist";

  let { list, checked, ontoggle }: { list: FoundList; checked: boolean; ontoggle: () => void } = $props();

  const empty = $derived(list.found === 0);
  const complete = $derived(list.found === list.total);
  const state = $derived(
    empty ? $t("found_playlists.none")
      : complete ? $t("found_playlists.all_found")
      : $tc(list.found, "found_playlists.some_one", "found_playlists.some_n", { n: formatNumber(list.found) }),
  );
</script>

<button type="button" role="checkbox" aria-checked={checked} disabled={empty} onclick={ontoggle}
        class="w-full min-h-19 px-4 max-sm:px-2.5 py-2.5 rounded-[14px] flex items-center gap-4 max-sm:gap-3 text-left transition-colors {empty ? '' : 'cursor-pointer hover:bg-(--rg-s2)'}">
  {#if checked}
    <span class="shrink-0 w-5.5 h-5.5 rounded-[7px] flex items-center justify-center bg-(--rg-g) text-(--rg-on-g)"><Icon icon="lucide:check" width={15} /></span>
  {:else}
    <span class="shrink-0 w-5.5 h-5.5 rounded-[7px] border-[1.5px] border-(--rg-mu) {empty ? 'opacity-50' : ''}"></span>
  {/if}
  {#if list.covers.length}
    <CoverMosaic covers={list.covers} class="shrink-0 w-13.5 h-13.5 rounded-[11px] overflow-hidden" />
  {:else}
    <span class="shrink-0 w-13.5 h-13.5 rounded-[11px] flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)"><Icon icon={empty ? "lucide:list-x" : "lucide:list-music"} width={22} /></span>
  {/if}
  <span class="flex-1 min-w-0">
    <span class="block truncate text-base font-bold">{list.name}</span>
    <span class="block mt-0.5 truncate text-[13px] text-(--rg-mu)" title={list.file}>{list.file}</span>
  </span>
  <span class="shrink-0 flex flex-col items-end">
    <span class="text-[14.5px] font-semibold">{$tc(list.total, "home.track_one", "home.tracks_n", { n: formatNumber(list.total) })}</span>
    <span class="mt-0.5 text-[13px] {complete ? 'text-(--rg-mu)' : 'text-(--rg-am)'}">{state}</span>
    <span class="mt-1.5 w-30 max-sm:w-20 h-1 rounded-full overflow-hidden bg-(--rg-bd2)">
      <span class="block h-1 rounded-full {complete ? 'bg-(--rg-g)' : 'bg-(--rg-am)'}" style:width="{(100 * list.found) / Math.max(1, list.total)}%"></span>
    </span>
  </span>
</button>
