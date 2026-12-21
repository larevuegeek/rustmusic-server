<script lang="ts">
  // Un des albums de la fenêtre « Séparer l'album » : en-tête teinté par sa pochette, titres à cocher.
  import Icon from "@iconify/svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import { coverColor } from "$lib/utils/coverColor";
  import { coverUrl } from "$lib/utils/cover";
  import { formatDuration, formatNumber } from "$lib/utils/format";
  import { commonArtist, yearSpan } from "$lib/utils/albumSplit";
  import type { TrackListRow } from "$lib/types/response/library";

  let { tracks, selected, single, ontoggle, ontoggleall }: {
    tracks: TrackListRow[];
    selected: Set<string>;
    /** Le seul album de la fenêtre : ses titres sur deux colonnes. */
    single: boolean;
    ontoggle: (id: string) => void;
    ontoggleall: () => void;
  } = $props();

  const artiste = $derived(commonArtist(tracks));
  const nom = $derived(artiste ?? $t("album_split.several"));
  const nombre = $derived($tc(tracks.length, "album_split.tracks_one", "album_split.tracks_n", { n: formatNumber(tracks.length) }));
  const ligne = $derived(`${yearSpan(tracks) ?? $t("album_split.no_year")}, ${nombre}`);
  const pochette = $derived(tracks.find((x) => x.thumbnail_path)?.thumbnail_path ?? null);
  const tous = $derived(tracks.every((x) => selected.has(x.id)));

  let teinte = $state({ h: 150, s: 0 });
  $effect(() => {
    const src = coverUrl(pochette);
    if (!src) {
      teinte = { h: 150, s: 0 };
      return;
    }
    coverColor(src).then((c) => {
      if (coverUrl(pochette) === src) teinte = c ?? { h: 150, s: 0 };
    });
  });
</script>

<div class="flex-[1_1_280px] min-w-0 rounded-[18px] border border-(--rg-bd) bg-(--rg-carte) overflow-hidden shadow-[0_2px_5px_rgba(0,0,0,0.05)] dark:shadow-[0_4px_12px_rgba(0,0,0,0.2)]">
  <div class="split-tint flex items-center gap-3.5 p-3.5 pr-3" style:--h={teinte.h} style:--s={teinte.s}>
    <span class="shrink-0 w-14 h-14 rounded-[11px] overflow-hidden flex items-center justify-center bg-(--rg-s2) text-(--rg-mu2) shadow-[0_6px_16px_rgba(0,0,0,0.28)]">
      {#if pochette}<CoverImg path={pochette} alt="" class="w-full h-full" />{:else}<Icon icon="material-symbols:album-outline" width={26} />{/if}
    </span>
    <div class="flex-1 min-w-0">
      <p class="truncate text-[17px] font-extrabold tracking-[-0.012em] text-(--rg-tx)" title={nom}>{nom}</p>
      <p class="mt-0.5 text-[13px] leading-[1.35] text-(--rg-tx2)">{ligne}</p>
    </div>
    <button type="button" class="shrink-0 h-8.5 px-3 rounded-full text-[12.5px] font-semibold whitespace-nowrap cursor-pointer text-(--rg-tx) bg-black/6 hover:bg-black/10 dark:bg-white/10 dark:hover:bg-white/16 transition-colors"
            onclick={ontoggleall}>{$t(tous ? "album_split.pick_none" : "album_split.pick_all")}</button>
  </div>
  <div class="p-2 {single ? 'sm:columns-2 gap-2' : ''}">
    {#each tracks as track (track.id)}
      {@const coche = selected.has(track.id)}
      <button type="button" role="checkbox" aria-checked={coche} onclick={() => ontoggle(track.id)}
              class="w-full h-10 mb-px min-w-0 px-2.5 flex items-center gap-2.5 rounded-[10px] text-left cursor-pointer transition-colors break-inside-avoid
                     {coche ? 'bg-(--rg-gbg)' : 'hover:bg-(--rg-s2)'}">
        <span class="shrink-0 w-4.5 h-4.5 rounded-md flex items-center justify-center {coche ? 'bg-(--rg-g) text-(--rg-on-g)' : 'border-[1.5px] border-(--rg-bd2)'}">
          {#if coche}<Icon icon="lucide:check" width={13} />{/if}
        </span>
        <span class="shrink-0 w-5 text-right text-[13px] tabular-nums text-(--rg-mu2)">{track.track_number ?? "—"}</span>
        <span class="flex-1 min-w-0 truncate text-[13.5px] font-medium text-(--rg-tx)">{track.title}</span>
        <span class="shrink-0 max-w-[38%] truncate text-[12.5px] tabular-nums text-(--rg-mu2)">{artiste ? formatDuration(track.duration) : (track.artist ?? "")}</span>
      </button>
    {/each}
  </div>
</div>
