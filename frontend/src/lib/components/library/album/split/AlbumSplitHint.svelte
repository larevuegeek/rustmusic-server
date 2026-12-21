<script lang="ts">
  // Le bandeau de la page album, seulement quand la proposition du serveur est sûre.
  import Icon from "@iconify/svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import { commonArtist, yearSpan } from "$lib/utils/albumSplit";
  import type { TrackListRow } from "$lib/types/response/library";

  let { tracks, groups, onopen, onignore }: { tracks: TrackListRow[]; groups: string[][]; onopen: () => void; onignore: () => void } = $props();

  const names = $derived(groups.map((g) => {
    const group = tracks.filter((x) => g.includes(x.id));
    const name = commonArtist(group) ?? $t("album_split.several");
    const years = yearSpan(group);
    return years ? `${name} (${years})` : name;
  }));
  const list = $derived(`${names.slice(0, -1).join(", ")} ${$t("smart.and")} ${names.at(-1)}`);
  const titre = $derived(names.length === 2 ? $t("album_split.hint_two") : $tc(names.length, "album_split.hint_n", "album_split.hint_n", { n: names.length }));
</script>

<div class="relative mb-4 flex flex-wrap items-center gap-x-3.5 gap-y-2.5 py-3 pl-4 pr-3 rounded-[14px] border border-(--rg-gbd) bg-(--rg-gbg)" role="group" aria-label={titre}>
  <Icon icon="lucide:split" width={20} class="shrink-0 text-(--rg-gtx)" />
  <div class="flex-[1_1_240px] min-w-0">
    <p class="text-sm font-bold text-(--rg-tx)">{titre}</p>
    <p class="mt-0.5 text-[13px] text-(--rg-tx2)">{$t("album_split.hint_text", { list })}</p>
  </div>
  <button type="button" class="shrink-0 h-9 px-4 rounded-full text-[13px] font-bold whitespace-nowrap cursor-pointer bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition" onclick={onopen}>{$t("album_split.hint_open")}</button>
  <button type="button" class="shrink-0 w-9 h-9 rounded-[10px] flex items-center justify-center cursor-pointer text-(--rg-tx2) hover:text-(--rg-tx) hover:bg-(--rg-hover) transition-colors"
          aria-label={$t("album_split.hint_off")} title={$t("album_split.hint_off")} onclick={onignore}><Icon icon="lucide:x" width={16} /></button>
</div>
