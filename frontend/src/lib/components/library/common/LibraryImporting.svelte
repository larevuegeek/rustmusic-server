<script lang="ts">
    // Premier import d'une bibliothèque : à la place d'une liste vide (« aucun morceau ne
    // correspond »), son avancement. La page se recharge à la fin de l'import.
    import Icon from "@iconify/svelte";
    import { t } from "$lib/i18n/i18n";
    import { sendOrToast } from "$lib/api/notify";
    import { libraryStore } from "$lib/stores/library/library.store";
    import DiscWatermark from "$lib/components/ui/deco/DiscWatermark.svelte";

    let { name, libraryId }: { name: string; libraryId: number } = $props();

    // Import d'un dossier, ou scan complet : le dernier événement de cette bibliothèque.
    const etat = $derived.by(() => {
        const tasks = $libraryStore.tasks;
        const imp = tasks?.["import-progress"];
        if (imp?.library_id === libraryId) {
            return { current: imp.current, total: imp.total, percent: Math.round(imp.percent), file: imp.file_name, found: null as number | null };
        }
        const scan = tasks?.["rescan-progress"];
        if (scan?.library_id === libraryId) {
            return { current: scan.current, total: scan.total, percent: scan.total > 0 ? Math.min(100, Math.round((scan.current * 100) / scan.total)) : 0, file: scan.file_name || null, found: null };
        }
        const listing = tasks?.["import-listing"];
        return { current: 0, total: 0, percent: 0, file: null, found: listing?.library_id === libraryId ? listing.found : null };
    });

    let annulation = $state(false);

    async function cancel() {
        annulation = true;
        await sendOrToast("/api/libraries/scan/cancel", "POST");
        libraryStore.refresh();
    }
</script>

<div class="h-full flex items-center justify-center px-6 pb-16">
    <section class="relative w-full max-w-xl overflow-hidden rounded-[24px] p-8 md:p-10 border border-(--rg-bd) bg-(--rg-creux)" aria-live="polite">
        <div class="hero-vert absolute inset-0 opacity-60 pointer-events-none" aria-hidden="true"></div>
        <DiscWatermark class="absolute -right-24 -top-24 w-80 h-80" />

        <div class="relative flex flex-col gap-4">
            <span class="w-12 h-12 rounded-2xl flex items-center justify-center bg-(--rg-gbg) border border-(--rg-gbd) text-(--rg-g)">
                <span class="w-5 h-5 rounded-full border-2 border-(--rg-g)/25 border-t-(--rg-g) animate-spin motion-reduce:animate-none" aria-hidden="true"></span>
            </span>

            <div class="flex flex-col gap-1.5">
                <p class="text-[12px] font-semibold uppercase tracking-[0.08em] text-(--rg-gtx)">{$t("library_importing.kicker")}</p>
                <h2 class="text-[26px] md:text-[30px] font-extrabold tracking-[-0.02em] leading-tight text-(--rg-tx)">{$t("library_importing.title", { name })}</h2>
                <p class="text-[14.5px] leading-relaxed text-(--rg-tx2)">{$t("library_importing.desc")}</p>
            </div>

            <div class="flex flex-col gap-2 mt-2">
                <div class="h-2.5 rounded-full overflow-hidden bg-(--rg-s2)" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={etat.percent}>
                    {#if etat.total > 0}
                        <div class="h-full rounded-full bg-(--rg-g) transition-[width] duration-500" style:width="{Math.max(etat.percent, 2)}%"></div>
                    {:else}
                        <!-- Les fichiers sont encore comptés : une barre qui va et vient -->
                        <div class="attente h-full w-1/3 rounded-full bg-(--rg-g)/70"></div>
                    {/if}
                </div>
                <p class="flex justify-between gap-4 text-[13px] text-(--rg-mu)">
                    <span>
                        {#if etat.total > 0}
                            {$t("library_importing.count", { current: etat.current.toLocaleString(), total: etat.total.toLocaleString() })}
                        {:else if etat.found}
                            {$t("library_importing.found", { n: etat.found.toLocaleString() })}
                        {:else}
                            {$t("library_importing.listing")}
                        {/if}
                    </span>
                    {#if etat.total > 0}<b class="font-semibold tabular-nums text-(--rg-tx2)">{etat.percent} %</b>{/if}
                </p>
                {#if etat.file}
                    <p class="flex items-center gap-1.5 text-[12px] text-(--rg-mu2) min-w-0">
                        <Icon icon="lucide:music-2" width={13} class="shrink-0" />
                        <span class="truncate" title={etat.file}>{etat.file}</span>
                    </p>
                {/if}
            </div>

            <div class="mt-1">
                <button type="button" onclick={cancel} disabled={annulation}
                        class="h-10 px-4 rounded-full flex items-center gap-2 text-[13px] font-semibold cursor-pointer transition-colors
                               text-(--rg-tx2) hover:text-red-500 hover:bg-red-500/10 disabled:opacity-50 disabled:cursor-wait">
                    <Icon icon="lucide:x" width={15} />
                    {$t("library_importing.cancel")}
                </button>
            </div>
        </div>
    </section>
</div>

<style>
    .attente {
        animation: va-et-vient 1.4s ease-in-out infinite alternate;
    }
    @keyframes va-et-vient {
        from { transform: translateX(-10%); }
        to { transform: translateX(210%); }
    }
    @media (prefers-reduced-motion: reduce) {
        .attente { animation: none; }
    }
</style>
