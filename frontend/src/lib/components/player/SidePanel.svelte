<script lang="ts">
    // Panneau de droite du lecteur (#71) : la file et les paroles en deux onglets d'un même
    // panneau, de même largeur, sur la pochette floutée. Un sélecteur en haut passe de l'un
    // à l'autre sans le fermer ; chaque onglet a sa ligne d'outils.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import LyricsTab from "$lib/components/player/LyricsTab.svelte";
    import PanelBackdrop from "$lib/components/player/PanelBackdrop.svelte";
    import QueueTab from "$lib/components/player/QueueTab.svelte";
    import { player } from "$lib/stores/player/player.store";
    import { closePanels, lyricsPanelOpened, queuePanelOpened, showPanel, type PanelTab } from "$lib/stores/ui/panels.store";
    import { stageFade, stageShown } from "$lib/stores/ui/nowPlayingStage.store";

    const ouvert = $derived($queuePanelOpened || $lyricsPanelOpened);
    // Lecteur affiché à gauche : un seul fond, sans ombre entre les deux ; seul, le panneau en porte une (#94).
    const avecLecteur = $derived($stageShown && (!!$player.media || !!$player.queue[$player.index]));

    // L'onglet reste affiché pendant que le panneau se referme.
    let onglet = $state<PanelTab>("queue");
    $effect(() => {
        if ($queuePanelOpened) onglet = "queue";
        else if ($lyricsPanelOpened) onglet = "lyrics";
    });

    // Contenu monté à l'ouverture, démonté une fois le panneau sorti de l'écran.
    let rendu = $state(false);
    $effect(() => {
        if (ouvert) {
            rendu = true;
            return;
        }
        const id = setTimeout(() => (rendu = false), 450);
        return () => clearTimeout(id);
    });

    const ONGLETS: { id: PanelTab; icon: string; label: string }[] = [
        { id: "queue", icon: "lucide:list-music", label: "queue_panel.title" },
        { id: "lyrics", icon: "lucide:mic-vocal", label: "player.lyrics" },
    ];

    function onKeyDown(e: KeyboardEvent) {
        if (e.key === "Escape" && ouvert) closePanels();
    }
</script>

<svelte:window onkeydown={onKeyDown} />

<button
    type="button"
    aria-label={$t("common.close")}
    tabindex="-1"
    class="fixed inset-0 z-40 bg-black/30 dark:bg-black/50 backdrop-blur-md transition-all duration-400 ease-[cubic-bezier(0.16,1,0.3,1)]
           {ouvert ? 'opacity-100 pointer-events-auto' : 'opacity-0 pointer-events-none'}"
    onclick={closePanels}
></button>

<aside
    class="shell-panneau fixed right-0 top-0 z-50 h-dvh w-full sm:w-lg lg:w-xl 2xl:w-2xl overflow-hidden flex flex-col text-white
           {avecLecteur ? '' : 'shadow-[-12px_0_60px_rgba(0,0,0,0.5)]'}
           {$stageFade ? 'transition-opacity duration-300 ease-out' : 'transform transition-transform duration-400 ease-[cubic-bezier(0.16,1,0.3,1)]'}
           {ouvert ? 'translate-x-0 opacity-100' : $stageFade ? 'opacity-0' : 'translate-x-full'}"
    aria-hidden={!ouvert}
    aria-label={$t(onglet === "queue" ? "queue_panel.title" : "player.lyrics")}
    inert={!ouvert}
    style="font-family: 'Figtree Variable', 'Inter Variable', system-ui, sans-serif;"
>
    {#if rendu}
        <PanelBackdrop side="right" />
        {#if avecLecteur}<div class="absolute inset-0 -z-10 bg-black/20 pointer-events-none" aria-hidden="true"></div>{/if}

        <!-- Sélecteur File | Paroles, et fermer -->
        <div class="relative z-20 flex justify-center px-16 pt-4 pb-1">
            <div role="group" aria-label={$t("player.panel_tabs")} class="flex p-1 gap-0.5 rounded-full bg-black/25 border border-white/10">
                {#each ONGLETS as o (o.id)}
                    {@const actif = onglet === o.id}
                    <button type="button" onclick={() => showPanel(o.id)} aria-pressed={actif}
                            class="flex items-center gap-1.5 h-8 px-4 rounded-full text-[13px] font-semibold cursor-pointer transition-colors duration-200
                                   {actif ? 'bg-white text-neutral-900 shadow-sm' : 'text-white/70 hover:text-white hover:bg-white/8'}">
                        <Icon icon={o.icon} width="15" />
                        {$t(o.label)}
                    </button>
                {/each}
            </div>
            <button type="button" onclick={closePanels} aria-label={$t("common.close")} title={$t("common.close")}
                    class="group absolute right-5 top-4 w-9 h-9 rounded-xl flex items-center justify-center cursor-pointer
                           bg-white/8 hover:bg-white/15 text-white/75 hover:text-white transition-colors">
                <Icon icon="lucide:x" width={17} class="group-hover:rotate-90 transition-transform duration-300 ease-[cubic-bezier(0.34,1.56,0.64,1)]" />
            </button>
        </div>

        <div class="relative z-10 flex-1 min-h-0 flex flex-col">
            {#if onglet === "queue"}
                <QueueTab />
            {:else}
                <LyricsTab />
            {/if}
        </div>
    {/if}
</aside>
