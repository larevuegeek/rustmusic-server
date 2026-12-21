<script lang="ts">
  // « Séparer l'album » (#108) : le découpage proposé par le serveur, ou fait à la main en
  // cochant les titres. Rien n'est écrit dans les fichiers.
  import Icon from "@iconify/svelte";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { fade, scale } from "svelte/transition";
  import { t, tc } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { toastFailure } from "$lib/api/notify";
  import { portal } from "$lib/utils/portal";
  import { formatNumber } from "$lib/utils/format";
  import { commonArtist, moveTracks, windowOrder } from "$lib/utils/albumSplit";
  import { splitAlbum } from "$lib/actions/library/AlbumSplitAction";
  import AlbumSplitGroup from "$lib/components/library/album/split/AlbumSplitGroup.svelte";
  import AlbumSplitNote from "$lib/components/library/album/split/AlbumSplitNote.svelte";
  import type { AlbumSplitInfo, TrackListRow } from "$lib/types/response/library";

  let { libraryId, albumId, title, onclose }: { libraryId: number; albumId: string; title: string; onclose: () => void } = $props();

  type Note = { kind: "sure" | "doubt" | "plain"; title: string; text: string; action?: { label: string; run: () => void } };

  let info = $state.raw<AlbumSplitInfo | null>(null);
  let tracks = $state.raw<TrackListRow[]>([]);
  let groups = $state.raw<string[][]>([]);
  let manual = $state(false);
  let byArtist = $state(false);
  let edited = $state(false);
  let applying = $state(false);
  const selected = new SvelteSet<string>();

  const byId = $derived(new Map(tracks.map((x) => [x.id, x])));
  const shown = $derived(groups.map((ids) => ids.flatMap((id) => byId.get(id) ?? [])));
  const single = $derived(groups.length < 2);
  const titre = $derived($t("album_split.title", { title }));

  /** Remet la proposition, ou tous les titres ensemble si elle n'est pas sûre. */
  function reset() {
    groups = info?.verdict === "sure" && !manual ? info.groups : [tracks.map((x) => x.id)];
    selected.clear();
    byArtist = edited = false;
  }

  function setMode(on: boolean) {
    if (manual === on) return;
    manual = on;
    reset();
  }

  function splitByArtist() {
    groups = info?.groups ?? groups;
    selected.clear();
    byArtist = true;
  }

  function toggle(id: string) {
    if (!selected.delete(id)) selected.add(id);
  }

  function toggleGroup(ids: string[]) {
    const all = ids.every((id) => selected.has(id));
    for (const id of ids) {
      if (all) selected.delete(id);
      else selected.add(id);
    }
  }

  function move(to: number | null) {
    groups = moveTracks(groups, new Set(selected), to, tracks.map((x) => x.id));
    selected.clear();
    edited = true;
  }

  function say(kind: Note["kind"], titleKey: string, textKey: string, action?: Note["action"]): Note {
    return { kind, title: $t(`album_split.${titleKey}`, { n: groups.length }), text: $t(`album_split.${textKey}`), action };
  }

  const note = $derived.by<Note>(() => {
    if (manual) return say("plain", "manual_title", "manual_text");
    if (edited) return say("plain", "edited_title", "edited_text", { label: $t("album_split.reset"), run: reset });
    if (byArtist) return say("plain", "by_artist_title", "by_artist_text");
    if (info?.verdict === "sure") return say("sure", "sure_title", info.doubled ? "sure_doubled" : "sure_text");
    if (info?.verdict === "one_artist") return say("doubt", "unsure_title", "unsure_one_artist");
    return say("doubt", "unsure_title", `unsure_${info?.verdict ?? "unclear"}`, { label: $t("album_split.by_artist"), run: splitByArtist });
  });

  async function apply() {
    if (single || applying) return;
    applying = true;
    const ok = await splitAlbum(libraryId, albumId, title, groups);
    applying = false;
    if (ok) onclose();
  }

  onMount(async () => {
    const base = `/api/libraries/${libraryId}/albums/${albumId}`;
    const [found, list] = await Promise.all([sendJson<AlbumSplitInfo>(`${base}/split`), sendJson<TrackListRow[]>(`${base}/tracks`)]);
    if (!toastFailure(found) || !toastFailure(list) || !list.result?.data?.length) return onclose();
    info = found.result?.data ?? null;
    tracks = windowOrder(list.result.data, info?.groups ?? []);
    reset();
  });

  const onglet = "h-8.5 px-4 rounded-full flex items-center gap-2 text-[13.5px] font-semibold whitespace-nowrap cursor-pointer transition-colors";
  const etat = (on: boolean) => (on ? "bg-(--rg-s2) text-(--rg-tx)" : "text-(--rg-mu) hover:text-(--rg-tx)");
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

{#if info}
<div use:portal>
<button type="button" class="fixed inset-0 z-9999 bg-black/60 backdrop-blur-sm cursor-default" onclick={onclose} aria-label={$t("common.close")} transition:fade={{ duration: 150 }}></button>

<div class="fixed inset-0 z-10000 flex items-center justify-center p-6 max-sm:p-2 pointer-events-none">
  <div class="relative w-full max-w-[980px] max-h-[88vh] max-sm:max-h-[94dvh] pointer-events-auto flex flex-col overflow-hidden rounded-3xl text-(--rg-tx) bg-(--rg-bg) border border-(--rg-bd2)
              shadow-[0_24px_60px_-12px_rgba(0,0,0,0.3)] dark:shadow-[0_30px_80px_-20px_rgba(0,0,0,0.9)]"
       role="dialog" aria-modal="true" aria-label={titre} transition:scale={{ duration: 180, start: 0.96 }}>

    <div class="shrink-0 flex flex-wrap items-center gap-x-4 gap-y-3 pt-6 pb-4.5 pl-7 pr-5.5 max-sm:pt-4 max-sm:px-4">
      <span class="shrink-0 w-13 h-13 max-sm:hidden rounded-[15px] flex items-center justify-center border border-(--rg-gbd) bg-(--rg-gbg) text-(--rg-gtx)"><Icon icon="lucide:split" width={24} /></span>
      <div class="flex-1 min-w-0">
        <h2 class="truncate text-[23px] max-sm:text-lg leading-[1.2] font-extrabold tracking-[-0.022em] text-(--rg-tx)" title={titre}>{titre}</h2>
        <p class="mt-1 text-sm text-(--rg-mu)">{$tc(tracks.length, "album_split.subtitle_one", "album_split.subtitle_n", { n: formatNumber(tracks.length) })}</p>
      </div>
      <div class="shrink-0 flex gap-1 p-1 rounded-full border border-(--rg-bd) bg-(--rg-carte) max-sm:order-last max-sm:w-full max-sm:*:flex-1 max-sm:*:justify-center" role="radiogroup" aria-label={titre}>
        <button type="button" role="radio" aria-checked={!manual} class="{onglet} {etat(!manual)}" onclick={() => setMode(false)}><Icon icon="lucide:wand-sparkles" width={15} />{$t("album_split.tab_auto")}</button>
        <button type="button" role="radio" aria-checked={manual} class="{onglet} {etat(manual)}" onclick={() => setMode(true)}>{$t("album_split.tab_manual")}</button>
      </div>
      <button type="button" class="shrink-0 w-10 h-10 rounded-full flex items-center justify-center cursor-pointer text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) transition-colors"
              aria-label={$t("common.close")} title={$t("common.close")} onclick={onclose}><Icon icon="lucide:x" width={18} /></button>
    </div>

    <AlbumSplitNote {...note} />

    <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app [scrollbar-gutter:stable] pl-7 pr-4.5 pb-6 max-sm:px-4">
      <div class="flex flex-wrap items-start gap-4">
        {#each shown as group, g (groups[g][0])}
          <AlbumSplitGroup tracks={group} {selected} {single} ontoggle={toggle} ontoggleall={() => toggleGroup(groups[g])} />
        {/each}
      </div>
    </div>

    <div class="shrink-0 min-h-18 flex flex-wrap items-center gap-2.5 py-3.5 pl-7 pr-5.5 max-sm:px-4 border-t border-(--rg-bd) bg-(--rg-carte)">
      {#if selected.size}
        <span class="text-sm font-bold whitespace-nowrap text-(--rg-gtx)">{$tc(selected.size, "album_split.selected_one", "album_split.selected_n", { n: formatNumber(selected.size) })}</span>
        <span class="text-sm whitespace-nowrap text-(--rg-mu)">{$t("album_split.move_to")}</span>
        {#if !single}
          {#each shown as group, g (groups[g][0])}
            {#if ![...selected].every((id) => groups[g].includes(id))}
              <button type="button" class="h-9.5 max-w-56 px-3.5 rounded-[10px] truncate border border-(--rg-bd2) bg-(--rg-s2) text-(--rg-tx) text-[13.5px] font-semibold cursor-pointer hover:border-(--rg-g) transition-colors"
                      onclick={() => move(g)}>{commonArtist(group) ?? $t("album_split.several")}</button>
            {/if}
          {/each}
        {/if}
        <button type="button" class="h-9.5 px-3.5 rounded-[10px] flex items-center gap-2 border border-(--rg-gbd) bg-(--rg-gbg) text-(--rg-gtx) text-[13.5px] font-bold whitespace-nowrap cursor-pointer hover:border-(--rg-g) transition-colors"
                onclick={() => move(null)}><Icon icon="lucide:plus" width={15} />{$t("album_split.new_album")}</button>
        <button type="button" class="ml-auto h-9.5 px-3 rounded-[10px] text-[13.5px] font-semibold whitespace-nowrap cursor-pointer text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) transition-colors"
                onclick={() => selected.clear()}>{$t("actions.deselect_all")}</button>
      {:else}
        <Icon icon="lucide:shield-check" width={17} class="shrink-0 text-(--rg-gtx)" />
        <p class="flex-[1_1_200px] min-w-0 text-[13px] text-(--rg-mu)">{$t("album_split.safe")}</p>
        <div class="flex items-center gap-2.5 ml-auto">
          <button type="button" class="shrink-0 h-11 px-4.5 rounded-full text-sm font-semibold whitespace-nowrap cursor-pointer text-(--rg-tx2) hover:text-(--rg-tx) hover:bg-(--rg-s2) transition-colors" onclick={onclose}>{$t("common.cancel")}</button>
          <button type="button" disabled={single || applying} onclick={apply}
                  class="shrink-0 h-11 px-6 rounded-full flex items-center gap-2 text-sm font-bold whitespace-nowrap transition
                         {single ? 'bg-(--rg-s2) text-(--rg-mu2)' : 'cursor-pointer bg-(--rg-g) text-(--rg-on-g) shadow-[0_8px_20px_-6px_rgba(34,197,94,0.5)] hover:brightness-110 disabled:opacity-60'}">
            {#if applying}<Icon icon="lucide:loader-2" width={16} class="animate-spin" />{/if}
            {single ? $t("album_split.confirm_none") : $t("album_split.confirm", { n: groups.length })}
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>
</div>
{/if}
