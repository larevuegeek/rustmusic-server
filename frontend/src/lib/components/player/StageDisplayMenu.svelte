<script lang="ts">
    // Panneau File / Paroles (#94) : menu « Affichage du lecteur », le fond et l'animation.
    // Mêmes réglages que dans Apparence › Lecteur, retenus par profil.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { stageFade, stageOnCover } from "$lib/stores/ui/nowPlayingStage.store";

    let ouvert = $state(false);
    let racine = $state<HTMLDivElement>();

    const groupes = $derived([
        {
            key: "now_playing_backdrop",
            label: $t("player.display_backdrop"),
            value: $stageOnCover ? "cover" : "interface",
            options: [
                { value: "interface", label: $t("settings.now_playing_backdrop_interface") },
                { value: "cover", label: $t("settings.now_playing_backdrop_cover") },
            ],
        },
        {
            key: "now_playing_motion",
            label: $t("player.display_motion"),
            value: $stageFade ? "fade" : "shutters",
            options: [
                { value: "shutters", label: $t("settings.now_playing_motion_shutters") },
                { value: "fade", label: $t("settings.now_playing_motion_fade") },
            ],
        },
    ] as const);

    function dehors(e: MouseEvent) {
        if (ouvert && racine && !racine.contains(e.target as Node)) ouvert = false;
    }
    function touche(e: KeyboardEvent) {
        if (ouvert && e.key === "Escape") {
            e.stopPropagation();
            ouvert = false;
        }
    }
</script>

<svelte:window onclick={dehors} onkeydown={touche} />

<div class="relative" bind:this={racine}>
    <button type="button" onclick={() => (ouvert = !ouvert)} aria-expanded={ouvert} aria-haspopup="dialog"
            title={$t("player.display")} aria-label={$t("player.display")}
            class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer transition-colors
                   {ouvert ? 'bg-white/12 text-white' : 'text-white/60 hover:text-white hover:bg-white/10'}">
        <Icon icon="lucide:sliders-horizontal" width={16} />
    </button>
    {#if ouvert}
        <div role="dialog" aria-label={$t("player.display")}
             class="absolute right-0 top-10 z-30 w-73 p-3.5 flex flex-col gap-3.5 rounded-[14px] border border-white/10 bg-[rgba(22,24,23,0.97)] text-left text-white shadow-[0_20px_50px_rgba(0,0,0,0.55)]">
            {#each groupes as g (g.key)}
                <div class="flex flex-col gap-2">
                    <div class="text-[12px] font-semibold text-white/60">{g.label}</div>
                    <div role="radiogroup" aria-label={g.label} class="grid grid-cols-2 gap-1 p-0.75 rounded-[10px] bg-white/6">
                        {#each g.options as o (o.value)}
                            {@const actif = g.value === o.value}
                            <button type="button" role="radio" aria-checked={actif} onclick={() => settingsStore.set(g.key, o.value)}
                                    class="h-7.5 px-2 rounded-lg text-[12.5px] font-semibold whitespace-nowrap cursor-pointer transition-colors
                                           {actif ? 'bg-white text-neutral-900' : 'text-white/72 hover:text-white'}">
                                {o.label}
                            </button>
                        {/each}
                    </div>
                </div>
            {/each}
            <div class="text-[11.5px] leading-[1.4] text-white/55">{$t("player.display_hint")}</div>
        </div>
    {/if}
</div>
