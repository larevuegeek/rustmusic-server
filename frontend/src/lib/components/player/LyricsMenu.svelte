<script lang="ts">
    // Onglet Paroles (#91) : menu « ⋯ », le suivi mot à mot ou ligne par ligne, le décalage et les actions.
    import Icon from "@iconify/svelte";

    import { t } from "#lib/i18n/i18n.ts";
    import LyricsOffset from "#lib/components/player/LyricsOffset.svelte";
    import { settingsStore } from "#lib/stores/settings/settings.store.ts";
    import { closeOnOutside } from "#lib/utils/portal.ts";

    let { words, timed, wordMode, savable, saveTitle, busy, onsave, ondownload, onprint, onrefresh }: {
        words: boolean;
        /** Paroles qui suivent la musique : elles seules se décalent. */
        timed: boolean;
        wordMode: boolean;
        savable: boolean;
        saveTitle: string;
        busy: boolean;
        onsave: () => void;
        ondownload: () => void;
        onprint: () => void;
        onrefresh: () => void;
    } = $props();

    let ouvert = $state(false);
    let racine = $state<HTMLDivElement>();

    const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
    const choix = [
        { mot: true, label: "lyrics.word_synced" },
        { mot: false, label: "lyrics.synced" },
    ] as const;

    function choisir(action: () => void) {
        ouvert = false;
        action();
    }
    $effect(() => {
        if (ouvert) return closeOnOutside(() => [racine], () => (ouvert = false));
    });
</script>

<div class="relative" bind:this={racine}>
    <button type="button" onclick={() => (ouvert = !ouvert)} aria-expanded={ouvert} aria-haspopup="menu"
            title={$t("lyrics.more")} aria-label={$t("lyrics.more")}
            class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer transition-colors
                   {ouvert ? 'bg-white/12 text-white' : 'text-white/60 hover:text-white hover:bg-white/10'}">
        <Icon icon={busy ? "lucide:loader-2" : "material-symbols:more-horiz"} width={busy ? 16 : 18} class={busy ? "animate-spin" : ""} />
    </button>
    {#if ouvert}
        <div role="menu" aria-label={$t("lyrics.more")}
             class="absolute right-0 top-10 z-30 w-72 py-1.5 text-left rounded-xl border bg-(--rg-carte) dark:bg-(--rg-s2) border-(--rg-bd) dark:border-[#2a312d]
                    shadow-[0_18px_40px_rgba(0,0,0,0.18)] dark:shadow-[0_18px_40px_rgba(0,0,0,0.6)]">
            {#if words}
                <div class="px-3.5 pt-1.5 pb-2.5 flex flex-col gap-2">
                    <div class="text-[12px] font-semibold text-(--rg-mu)">{$t("lyrics.follow")}</div>
                    <div role="radiogroup" aria-label={$t("lyrics.follow")} class="grid grid-cols-2 gap-1 p-0.75 rounded-[10px] bg-(--rg-s2) dark:bg-white/6">
                        {#each choix as c (c.label)}
                            {@const actif = wordMode === c.mot}
                            <button type="button" role="radio" aria-checked={actif} onclick={() => settingsStore.set("lyrics_word_sync", c.mot ? "true" : "false")}
                                    class="h-7.5 px-2 rounded-lg text-[12.5px] font-semibold whitespace-nowrap cursor-pointer transition-colors
                                           {actif ? 'bg-(--rg-carte) text-(--rg-tx) dark:bg-white dark:text-neutral-900' : 'text-(--rg-mu) hover:text-(--rg-tx) dark:text-white/72 dark:hover:text-white'}">
                                {$t(c.label)}
                            </button>
                        {/each}
                    </div>
                </div>
                <div class="h-px mx-3 mb-1 bg-(--rg-bd) dark:bg-white/8"></div>
            {/if}
            {#if timed}<LyricsOffset />{/if}
            {#if savable}
                <button type="button" role="menuitem" class={ligne} title={saveTitle} onclick={() => choisir(onsave)}>
                    <Icon icon="lucide:save" width="14" class="opacity-60" />
                    {$t("lyrics.save")}
                </button>
            {/if}
            <button type="button" role="menuitem" class={ligne} onclick={() => choisir(ondownload)}>
                <Icon icon="lucide:download" width="14" class="opacity-60" />
                <span class="flex-1">{$t("lyrics.download")}</span>
                <span class="text-xs text-(--rg-mu)">.txt</span>
            </button>
            <button type="button" role="menuitem" class={ligne} onclick={() => choisir(onprint)}>
                <Icon icon="lucide:printer" width="14" class="opacity-60" />
                {$t("lyrics.print_hint")}
            </button>
            <div class="h-px mx-3 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
            <button type="button" role="menuitem" class={ligne} onclick={() => choisir(onrefresh)}>
                <Icon icon="lucide:refresh-cw" width="14" class="opacity-60" />
                {$t("lyrics.search_again")}
            </button>
        </div>
    {/if}
</div>
