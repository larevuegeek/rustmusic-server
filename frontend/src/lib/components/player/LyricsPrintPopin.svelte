<script lang="ts">
    // Mise en page des paroles avant impression (karaoké, répétition…) : taille, colonnes,
    // en-tête au choix, avec l'aperçu de la feuille. Les choix restent pour la fois suivante.
    import Icon from "@iconify/svelte";
    import { t } from "$lib/i18n/i18n";
    import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
    import PopinFooter from "$lib/components/ui/popin/PopinFooter.svelte";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { printHtml, printPage, PRINT_DEFAULTS, type PrintData, type PrintOptions } from "$lib/utils/lyricsExport";

    let { data }: { data: PrintData } = $props();

    const KEY = "rustmusic.lyrics_print";
    function load(): PrintOptions {
        try {
            return { ...PRINT_DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
        } catch {
            return { ...PRINT_DEFAULTS };
        }
    }
    let o = $state<PrintOptions>(load());
    $effect(() => {
        try {
            localStorage.setItem(KEY, JSON.stringify(o));
        } catch { /* stockage refusé : les choix ne durent que la session */ }
    });

    const preview = $derived(printHtml(o, data, true));

    // Feuille A4 (794 × 1123 px à 96 ppp) réduite à la largeur de l'aperçu.
    const PAGE_W = 794;
    const PAGE_H = 1123;
    let boxWidth = $state(260);
    const zoom = $derived(boxWidth / PAGE_W);

    function print() {
        printPage(printHtml(o, data));
        popinStore.close();
    }

    const seg = (on: boolean) =>
        `flex-1 h-8 rounded-lg text-xs font-semibold cursor-pointer flex items-center justify-center gap-1.5 transition-colors ${
            on ? "bg-(--rg-g) text-(--rg-on-g)" : "text-(--rg-tx2) hover:bg-(--rg-hover) hover:text-(--rg-tx)"
        }`;
</script>

<div class="grid sm:grid-cols-[1fr_260px] gap-6">
    <div class="space-y-5 min-w-0">
        <div>
            <div class="flex items-center justify-between text-sm font-medium text-(--rg-tx)">
                <label for="lyrics-print-size">{$t("lyrics.print_font_size")}</label>
                <span class="tabular-nums text-(--rg-tx2)">{o.fontSize} pt</span>
            </div>
            <input id="lyrics-print-size" type="range" min="10" max="48" step="1" bind:value={o.fontSize} class="w-full mt-2 accent-(--rg-g)" />
        </div>

        <div>
            <div class="text-sm font-medium text-(--rg-tx) mb-2">{$t("lyrics.print_align")}</div>
            <div class="flex gap-1 p-1 rounded-xl bg-(--rg-creux)">
                <button type="button" class={seg(o.align === "left")} onclick={() => (o.align = "left")}>
                    <Icon icon="lucide:align-left" width={14} />{$t("lyrics.print_align_left")}
                </button>
                <button type="button" class={seg(o.align === "center")} onclick={() => (o.align = "center")}>
                    <Icon icon="lucide:align-center" width={14} />{$t("lyrics.print_align_center")}
                </button>
            </div>
        </div>

        <div>
            <div class="text-sm font-medium text-(--rg-tx) mb-2">{$t("lyrics.print_columns")}</div>
            <div class="flex gap-1 p-1 rounded-xl bg-(--rg-creux)">
                <button type="button" class={seg(o.columns === 1)} onclick={() => (o.columns = 1)}>
                    <Icon icon="lucide:rectangle-vertical" width={14} />1
                </button>
                <button type="button" class={seg(o.columns === 2)} onclick={() => (o.columns = 2)}>
                    <Icon icon="lucide:columns-2" width={14} />2
                </button>
            </div>
        </div>

        <div class="space-y-3">
            <div class="flex items-center justify-between gap-3 text-sm text-(--rg-tx)">
                <span>{$t("lyrics.print_show_title")}</span>
                <ToggleSwitch checked={o.showTitle} label={$t("lyrics.print_show_title")} onclick={() => (o.showTitle = !o.showTitle)} />
            </div>
            <div class="flex items-center justify-between gap-3 text-sm text-(--rg-tx)">
                <span>{$t("lyrics.print_show_album")}</span>
                <ToggleSwitch checked={o.showAlbum} label={$t("lyrics.print_show_album")} onclick={() => (o.showAlbum = !o.showAlbum)} />
            </div>
            <div class="flex items-center justify-between gap-3 text-sm {data.cover ? 'text-(--rg-tx)' : 'text-(--rg-tx2) opacity-60'}">
                <span>{$t("lyrics.print_show_cover")}</span>
                <ToggleSwitch checked={o.showCover && !!data.cover} disabled={!data.cover} label={$t("lyrics.print_show_cover")} onclick={() => (o.showCover = !o.showCover)} />
            </div>
        </div>
    </div>

    <div class="min-w-0">
        <div class="text-xs font-medium text-(--rg-tx2) mb-2">{$t("lyrics.print_preview")}</div>
        <div bind:clientWidth={boxWidth} class="relative w-full overflow-hidden rounded-md bg-white shadow-lg ring-1 ring-black/10"
             style="height: {PAGE_H * zoom}px">
            <iframe title={$t("lyrics.print_preview")} srcdoc={preview} tabindex="-1"
                    class="absolute top-0 left-0 border-0 pointer-events-none origin-top-left"
                    style="width: {PAGE_W}px; height: {PAGE_H}px; transform: scale({zoom})"></iframe>
        </div>
    </div>
</div>

<PopinFooter bleed cancelLabel={$t("common.cancel")} oncancel={() => popinStore.close()}
             submitLabel={$t("lyrics.print")} submitIcon="lucide:printer" onsubmit={print} submitDisabled={!data.text} />
