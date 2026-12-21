<script lang="ts">
  // « 5 playlists trouvées » (#116) : les listes vues pendant l'analyse, à cocher puis importer.
  // Le fichier d'origine n'est jamais modifié.
  import Icon from "@iconify/svelte";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { fade, scale } from "svelte/transition";
  import { t, tc } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { toastFailure } from "$lib/api/notify";
  import { motion } from "$lib/utils/motion";
  import { portal } from "$lib/utils/portal";
  import { formatNumber } from "$lib/utils/format";
  import { importChoice, offered } from "$lib/utils/foundPlaylists";
  import { importFoundPlaylists } from "$lib/actions/playlist/FoundPlaylistsAction";
  import FoundPlaylistRow from "$lib/components/library/playlists/FoundPlaylistRow.svelte";
  import type { FoundLists } from "$lib/types/response/playlist";

  let { library, onclose }: { library: number; onclose: () => void } = $props();

  let found = $state.raw<FoundLists | null>(null);
  let importing = $state(false);
  let dialog = $state<HTMLElement>();
  const checked = new SvelteSet<number>();

  const lists = $derived(found?.lists ?? []);
  const title = $derived(
    !found ? $t("found_playlists.menu") : $tc(lists.length, "found_playlists.title_one", "found_playlists.title_n", { n: formatNumber(lists.length) }),
  );
  const subtitle = $derived(found?.folder ? $t("found_playlists.subtitle", { folder: found.folder }) : $t("found_playlists.subtitle_n"));
  const confirm = $derived(
    !checked.size ? $t("found_playlists.import_none") : $tc(checked.size, "found_playlists.import_one", "found_playlists.import_n", { n: formatNumber(checked.size) }),
  );

  function toggle(id: number) {
    if (!importing && !checked.delete(id)) checked.add(id);
  }

  async function apply() {
    if (!checked.size || importing) return;
    importing = true;
    const { chosen, refused } = importChoice(lists, checked);
    const ok = await importFoundPlaylists(library, chosen, refused);
    importing = false;
    if (ok) onclose();
  }

  onMount(async () => {
    dialog?.focus();
    const outcome = await sendJson<FoundLists>(`/api/found-playlists/${library}`);
    if (!toastFailure(outcome, $t("found_playlists.menu"))) return onclose();
    found = outcome.result?.data ?? { folder: null, lists: [] };
    for (const id of offered(found.lists)) checked.add(id);
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div use:portal>
<button type="button" tabindex="-1" class="fixed inset-0 z-9999 bg-black/60 backdrop-blur-sm cursor-default" onclick={onclose} aria-label={$t("common.close")} transition:fade={{ duration: motion(150) }}></button>

<div class="fixed inset-0 z-10000 flex items-center justify-center p-6 max-sm:p-2 pointer-events-none">
  <div bind:this={dialog} tabindex="-1" role="dialog" aria-modal="true" aria-label={title} transition:scale={{ duration: motion(180), start: 0.96 }}
       class="relative w-full max-w-[760px] max-h-[88vh] max-sm:max-h-[94dvh] pointer-events-auto outline-none flex flex-col overflow-hidden rounded-3xl text-(--rg-tx) bg-(--rg-bg) border border-(--rg-bd2)
              shadow-[0_24px_60px_-12px_rgba(0,0,0,0.3)] dark:shadow-[0_30px_80px_-20px_rgba(0,0,0,0.9)]">
    <div class="shrink-0 flex items-center gap-4 pt-6 pb-4 pl-7 pr-5.5 max-sm:pt-4 max-sm:px-4">
      <span class="shrink-0 w-13 h-13 max-sm:hidden rounded-[15px] flex items-center justify-center border border-(--rg-gbd) bg-(--rg-gbg) text-(--rg-gtx)"><Icon icon="lucide:list-music" width={24} /></span>
      <div class="flex-1 min-w-0">
        <h2 class="truncate text-[23px] max-sm:text-lg leading-[1.2] font-extrabold tracking-[-0.022em]">{title}</h2>
        <p class="mt-1 truncate text-[14.5px] text-(--rg-mu)">{subtitle}</p>
      </div>
      <button type="button" class="shrink-0 w-10 h-10 rounded-full flex items-center justify-center cursor-pointer text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) transition-colors"
              aria-label={$t("common.close")} title={$t("common.close")} onclick={onclose}><Icon icon="lucide:x" width={18} /></button>
    </div>

    <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app px-3 max-sm:px-1.5 pb-3" role="group" aria-label={$t("found_playlists.group")}>
      {#if !found}
        <p class="h-40 flex items-center justify-center gap-2.5 text-[14.5px] text-(--rg-mu)"><Icon icon="lucide:loader-2" width={18} class="animate-spin motion-reduce:animate-none" />{$t("found_playlists.reading")}</p>
      {/if}
      {#each lists as list (list.id)}
        <FoundPlaylistRow {list} checked={checked.has(list.id)} ontoggle={() => toggle(list.id)} />
      {/each}
    </div>

    <div class="shrink-0 min-h-18 flex flex-wrap items-center gap-3 py-3.5 pl-7 pr-5.5 max-sm:px-4 border-t border-(--rg-bd) bg-(--rg-carte)">
      <p class="flex-[1_1_220px] min-w-0 text-[13.5px] leading-[1.45] text-(--rg-mu)">{$t("found_playlists.note")}</p>
      <div class="flex items-center gap-2.5 ml-auto">
        <button type="button" class="shrink-0 h-11 px-4.5 rounded-full text-[14.5px] font-semibold whitespace-nowrap cursor-pointer text-(--rg-tx2) hover:text-(--rg-tx) hover:bg-(--rg-s2) transition-colors" onclick={onclose}>{$t("found_playlists.later")}</button>
        <button type="button" disabled={!checked.size || importing} onclick={apply}
                class="shrink-0 h-11 px-6 rounded-full flex items-center gap-2 text-[14.5px] font-bold whitespace-nowrap transition
                       {checked.size ? 'cursor-pointer bg-(--rg-g) text-(--rg-on-g) shadow-[0_8px_20px_-6px_rgba(34,197,94,0.5)] hover:brightness-110 disabled:opacity-60' : 'bg-(--rg-s2) text-(--rg-mu2)'}">
          {#if importing}<Icon icon="lucide:loader-2" width={16} class="animate-spin motion-reduce:animate-none" />{/if}{confirm}
        </button>
      </div>
    </div>
  </div>
</div>
</div>
