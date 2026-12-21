<script lang="ts">
// Tuile de l'onglet Qualité (comme la carte de genre) : mosaïque de quatre pochettes
// teintée à la couleur du niveau, sur-titre (« Niveau », « Résolution »…) et titre
// (« Hi-Res », « 24/96 »). Dessous : albums · titres, puis les albums mixtes (tuile de
// niveau) ou les artistes phares. Au survol : un mix de cent titres de ces albums.
import Icon from "@iconify/svelte";
import { t, tc } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import { handleAlbumsMix } from "$lib/actions/library/PlayAction";
import { mosaicCovers, tierAccent, topArtists, soundsOf, tracksOf, type QualityTier } from "$lib/utils/quality";
import type { AlbumListRow } from "$lib/types/response/library";

let {
    libraryId,
    tier,
    group = null,
    kicker,
    title,
    albums,
    href,
    mixed = 0,
}: {
    libraryId: number;
    tier: QualityTier;
    /** Un groupe du niveau, sinon le niveau entier. */
    group?: string | null;
    kicker: string;
    title: string;
    albums: AlbumListRow[];
    href: string;
    /** Tuile de niveau : ses albums mixtes, à signaler sous la tuile. */
    mixed?: number;
} = $props();

const covers = $derived(mosaicCovers(albums));
const pick = $derived({ tier: tier.key, group });
const titres = $derived(tracksOf(albums, pick, $t("quality_view.no_format")));
const artistes = $derived(mixed > 0 ? "" : topArtists(albums).join(", "));
const h = $derived(tier.hue);
const c = $derived(tier.chroma);

function mix(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    void handleAlbumsMix(libraryId, albums.map((a) => a.id), soundsOf(albums, pick, $t("quality_view.no_format")));
}
</script>

<a {href} class="group relative flex flex-col gap-3 min-w-0 cursor-pointer" style="--gc: {tierAccent(tier)}">
    <div class="relative aspect-square rounded-[14px] overflow-hidden grid grid-cols-2 grid-rows-2 gap-0.5 isolate bg-(--rg-bg)
                shadow-[0_10px_28px_rgba(0,0,0,0.25)] dark:shadow-[0_10px_28px_rgba(0,0,0,0.4)] transition-shadow
                group-hover:shadow-[0_0_0_2px_var(--gc),0_14px_32px_rgba(0,0,0,0.4)]">
        {#each [0, 1, 2, 3] as k (k)}
            {#if covers[k]}
                <CoverImg path={covers[k]} alt="" class="w-full h-full" />
            {:else}
                <!-- Case sans pochette : un dégradé dans la teinte du niveau. -->
                <span style="background: linear-gradient({135 + k * 40}deg, oklch({0.55 - k * 0.06} {0.1 * c} {(h + k * 23) % 360}), oklch(0.2 {0.04 * c} {(h + k * 23) % 360}))"></span>
            {/if}
        {/each}
        <div class="absolute inset-0 z-1 opacity-90 pointer-events-none bg-[linear-gradient(180deg,transparent_35%,color-mix(in_oklch,var(--gc)_35%,#000_65%)_100%)]"></div>

        <div class="absolute left-3.5 right-3.5 bottom-3 z-2 flex flex-col gap-0.5">
            <span class="w-7 h-0.75 mb-2 rounded-full bg-(--gc)"></span>
            <span class="text-[10.5px] font-bold uppercase tracking-[0.12em] text-white/75">{kicker}</span>
            <span class="text-[22px] max-[900px]:text-lg font-extrabold tracking-[-0.02em] leading-[1.1] text-white line-clamp-2 [text-shadow:0_2px_12px_rgba(0,0,0,0.5)]" {title}>{title}</span>
        </div>

        <div class="absolute right-3 top-3 z-3 opacity-0 -translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 focus-within:opacity-100 transition-all duration-150">
            <button type="button" class="w-10 h-10 rounded-full flex items-center justify-center cursor-pointer shadow-[0_6px_16px_rgba(0,0,0,0.5)] bg-(--rg-g) text-(--rg-on-g)"
                    title={$t("quality_view.mix", { name: title })} aria-label={$t("quality_view.mix", { name: title })} onclick={mix}>
                <Icon icon="material-symbols:play-arrow-rounded" width="24" />
            </button>
        </div>
    </div>

    <div class="flex flex-col gap-0.75 px-0.5 min-w-0">
        <div class="flex gap-1.5 whitespace-nowrap text-[13px] text-(--rg-mu)">
            <span><b class="font-semibold text-(--rg-tx2)">{formatNumber(albums.length)}</b> {$tc(albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
            <span>·</span>
            <span><b class="font-semibold text-(--rg-tx2)">{formatNumber(titres)}</b> {$tc(titres, "library_head.tracks_one", "library_head.tracks_n")}</span>
        </div>
        {#if mixed > 0}
            <div class="truncate text-[12.5px] text-(--rg-mu2)">{$tc(mixed, "quality_view.mixed_one", "quality_view.mixed_n", { n: formatNumber(mixed) })}</div>
        {:else if artistes}
            <div class="truncate text-[12.5px] text-(--rg-mu2)" title={artistes}>{artistes}</div>
        {/if}
    </div>
</a>
