<script lang="ts">
    import { afterNavigate, goto } from "$app/navigation";
    import { page } from "$app/state";
    import { onMount } from "svelte";
    import { fade } from "svelte/transition";

    import { t } from "$lib/i18n/i18n";
    import Titlebar from "$lib/components/header/Titlebar.svelte";
    import MiniPlayer from "$lib/components/player/MiniPlayer.svelte";
    import Player from "$lib/components/player/Player.svelte";
    import SidePanel from "$lib/components/player/SidePanel.svelte";
    import NowPlayingStage from "$lib/components/player/NowPlayingStage.svelte";
    import Sidebar from "$lib/components/sidebar/Sidebar.svelte";
    import Popin from "$lib/components/ui/popin/Popin.svelte";
    import Toast from "$lib/components/ui/toast/Toast.svelte";
    import ProfilSelectorScreen from "$lib/components/profil/ProfilSelectorScreen.svelte";
    import SupportPrompt from "$lib/components/support/SupportPrompt.svelte";
    import AmpRemote from "$lib/components/remote/AmpRemote.svelte";
    import LibraryTabs from "$lib/components/library/common/LibraryTabs.svelte";
    import SelectionBar from "$lib/components/ui/selection/SelectionBar.svelte";
    import { migrateShellSettings } from "$lib/stores/ui/shellSettings.store";
    import { playOnStartIfWanted, startPlaybackEffects } from "$lib/utils/playbackEffects";
    import { showWhatsNewIfDue } from "$lib/actions/whatsNew/WhatsNewAction";
    import { outputStore } from "$lib/stores/audio/output.store";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { player } from "$lib/stores/player/player.store";
    import { miniInWindow, miniPlayerActive } from "$lib/stores/ui/miniPlayer.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import { motion } from "$lib/utils/motion";
    import { readPlacement } from "$lib/config/libraryLayout";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import type { Library } from "$lib/types/response/library";

    let { children } = $props();

    onMount(() => {
        // La file laissée par ce profil (sur cet appareil ou un autre) ; elle repart seule si le réglage le veut
        void player.restore().then(playOnStartIfWanted);
        // Sortie et appareils du réseau ; le partage DLNA pour un administrateur
        outputStore.init(page.data.me?.user.role === "admin");
        // Habillage retenu par une version précédente dans ce navigateur : repris dans le profil
        void migrateShellSettings();
        // Veille de l'écran et notifications (réglages Général)
        const stopEffects = startPlaybackEffects();
        // Suivi des scans : interroge le serveur tant qu'une tâche tourne
        const stopWatch = libraryStore.watch();
        return () => {
            stopEffects();
            stopWatch();
        };
    });

    // Nouveautés de la version à l'arrivée (0.4), sauf masquées ou sans bibliothèque
    onMount(() => showWhatsNewIfDue((page.data.libraries ?? []).length > 0));

    // Mobile : le tiroir se referme une fois la page choisie
    afterNavigate(() => sidebarOpen.set(false));

    // Mot de passe provisoire : seule la page du compte, même en naviguant dans l'application
    // (le load du layout ne se relance plus à chaque page).
    $effect(() => {
        if (page.data.me?.user.must_change_password && page.url.pathname !== "/account/settings/account") {
            void goto("/account/settings/account", { replaceState: true });
        }
    });

    // Le fondu ne rejoue pas à chaque onglet d'une bibliothèque ou des réglages : leur layout reste en place.
    const cleTransition = $derived.by(() => {
        const path = page.url.pathname;
        if (path.startsWith("/account/settings")) return "/account/settings";
        const lib = path.match(/^\/library\/\d+/);
        return lib ? lib[0] : path;
    });

    // Sections en haut (« En haut » ou « Les deux », Apparence) : la rangée suit partout, réglages
    // compris (on en sort en un clic), sauf avec un mot de passe provisoire. « À gauche » s'en passe.
    const tabsEnHaut = $derived(!page.data.me?.user.must_change_password && readPlacement($settingsStore.library_tabs_position) !== "sidebar");
    // Même bibliothèque que la barre latérale : celle de l'adresse, sinon celle par défaut.
    const libraryId = $derived.by(() => {
        const libraries = (page.data.libraries ?? []) as Library[];
        const ouverte = page.url.pathname.startsWith("/library/") ? libraries.find((l) => l.id === Number(page.params.id)) : undefined;
        return (ouverte ?? libraries.find((l) => l.is_default) ?? libraries[0])?.id ?? null;
    });

    // Mini-lecteur sans fenêtre d'incrustation (navigateur qui ne la propose pas) : il prend la
    // place de l'application dans l'onglet, qui reste montée derrière (pages et lecture intactes).
    const miniDansOnglet = $derived($miniPlayerActive && !$miniInWindow);

    // Sélection multiple partout, comme la 0.4 (playlists, recherche…) ; une bibliothèque affiche déjà la sienne.
    const selectionHorsBibliotheque = $derived(!page.url.pathname.startsWith("/library/"));
</script>

<div class="w-screen h-screen flex flex-col bg-(--c-fond) dark:bg-zinc-950 text-gray-900 dark:text-gray-100 overflow-hidden {miniDansOnglet ? 'hidden' : ''}">
    <!-- Barre unique : la marque, la navigation, la recherche et les actions. -->
    <Titlebar />

    <div class="flex grow overflow-hidden relative">
        <!-- Fond du tiroir (mobile) : un clic à côté le referme -->
        {#if $sidebarOpen}
            <button
                type="button"
                class="fixed inset-0 z-30 bg-black/50 backdrop-blur-sm cursor-default md:hidden"
                onclick={() => sidebarOpen.set(false)}
                aria-label={$t("menu.close_menu")}
                transition:fade={{ duration: motion(150) }}
            ></button>
        {/if}

        <!-- Barre latérale : fixe sur ordinateur, tiroir sur mobile -->
        <!-- Lecteur réduit : sa vignette se pose en bas à gauche, le pied de la barre remonte. -->
        <div class="fixed md:relative inset-y-0 left-0 z-40 md:z-auto h-full transition-[translate,padding] duration-300 ease-out motion-reduce:transition-none
                    {$sidebarOpen ? 'translate-x-0 shadow-2xl md:shadow-none' : '-translate-x-full md:translate-x-0'}
                    {$settingsStore.player_collapsed === 'true' ? 'pb-19' : ''}">
            <Sidebar />
        </div>

        <!-- Contenu principal -->
        <main class="grow overflow-hidden flex flex-col min-w-0">
            {#if tabsEnHaut}
                <div class="shrink-0 px-3 md:px-6 py-2 bg-black/2 dark:bg-white/2 border-b border-(--c-bord) dark:border-white/6">
                    <LibraryTabs {libraryId} />
                </div>
            {/if}
            {#key cleTransition}
                <div class="shell-page flex-1 min-h-0" in:fade={{ duration: motion(120) }}>
                    {@render children()}
                </div>
            {/key}
        </main>
    </div>

    <Player />
    <SidePanel />
    <NowPlayingStage />
</div>

{#if miniDansOnglet}
    <div class="fixed inset-0 bg-(--c-fond) dark:bg-zinc-950">
        <MiniPlayer />
    </div>
{/if}

<!-- Télécommande d'ampli (0.4) : languette au bord droit, pour un administrateur qui l'a activée. -->
<AmpRemote />

{#if selectionHorsBibliotheque}
    <SelectionBar />
{/if}

<Popin />
<Toast />
<ProfilSelectorScreen />
<SupportPrompt />
