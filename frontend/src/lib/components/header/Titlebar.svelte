<script lang="ts">
    // Barre du haut (barre de titre de la 0.4) : la marque et le repli de la barre latérale,
    // puis la navigation, la recherche, et les actions — minuteur, mini-lecteur, thème, profil.
    // Dans le navigateur, pas de contrôles de fenêtre : le mini-lecteur garde leur place.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import ProfilSelectorInput from "$lib/components/header/ProfilSelectorInput.svelte";
    import SleepTimerButton from "$lib/components/player/SleepTimerButton.svelte";
    import SearchAutocomplete from "$lib/components/search/SearchAutocomplete.svelte";
    import SidebarButton from "$lib/components/sidebar/SidebarButton.svelte";
    import LogoRustMusic from "$lib/components/ui/logo/LogoRustMusic.svelte";
    import SwitchTheme from "$lib/components/ui/input/SwitchTheme.svelte";
    import WhatsNewButton from "$lib/components/whatsnew/WhatsNewButton.svelte";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { page } from "$app/state";
    import { isButtonShown, type ButtonKey } from "$lib/config/shownButtons";
    import { miniPlayerActive, toggleMiniPlayer } from "$lib/stores/ui/miniPlayer.store";
    import { shellSettings } from "$lib/stores/ui/shellSettings.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";

    const replie = $derived($shellSettings.sidebar_collapsed);
    // Boutons masqués dans Apparence › Boutons affichés (#61)
    const voir = $derived((cle: ButtonKey) => isButtonShown($settingsStore, cle));
    // Barre dépliée : un menu « ⋯ » ou « ⋮ » peut accueillir « Replier la barre » (#89).
    const menuBarre = $derived($shellSettings.show_open_buttons || ((page.data.libraries ?? []) as unknown[]).length > 0);
    // Recherche centrée (défaut) : trois colonnes, les deux côtés de même largeur (#88).
    const centree = $derived(voir("topbar_search") && $settingsStore.top_search_align !== "left");
</script>

{#snippet separateur()}
    <span class="w-px h-6 shrink-0 bg-(--c-bord) dark:bg-white/10"></span>
{/snippet}

<header
    class="shell-barre relative z-30 flex items-center h-15 select-none shrink-0
           bg-(--c-barre) dark:bg-zinc-950/50 backdrop-blur-md border-b border-(--c-bord) dark:border-white/6"
    style="font-family: 'Figtree Variable', 'Inter Variable', system-ui, sans-serif;"
>
    <!-- Marque. `sidebar` pour les couleurs du bouton, pas pour le fond. Le bouton de repli suit
         le logo, presque collé ; caché sur mobile, où la barre s'ouvre par le menu. -->
    <div class="sidebar hidden sm:flex items-center gap-1 h-full pl-5 pr-3 shrink-0">
        <a href="/account" class="flex" aria-label={$t("nav.home")}><LogoRustMusic width={140} /></a>
        <!-- Masqué, il passe dans la barre latérale ; il revient ici si elle n'a pas de menu « ⋯ ». -->
        {#if voir("topbar_sidebar") || (!replie && !menuBarre)}
        <span class="hidden md:flex">
            <SidebarButton
                icon={replie ? "material-symbols:left-panel-open-outline-rounded" : "material-symbols:left-panel-close-outline-rounded"}
                label={replie ? $t("sidebar.expand") : $t("sidebar.collapse")}
                taille={18}
                onclick={() => shellSettings.toggle("sidebar_collapsed")}
            />
        </span>
        {/if}
    </div>

    <span class="hidden sm:flex">{@render separateur()}</span>

    <!-- Centrée, la recherche cède la place avant les côtés, qui gardent leur contenu. -->
    <div class="flex-1 min-w-0 h-full gap-2 md:gap-3 px-3 md:px-4
                {centree ? 'grid items-center grid-cols-[minmax(max-content,1fr)_minmax(10rem,35rem)_minmax(max-content,1fr)]' : 'flex items-center'}">
        <div class="{centree ? 'flex items-center gap-2 md:gap-3' : 'contents'}">
        <!-- Menu (mobile) -->
        <button
            type="button"
            onclick={() => sidebarOpen.update((open) => !open)}
            class="flex md:hidden items-center justify-center w-9 h-9 rounded-lg cursor-pointer transition-colors
                   text-neutral-600 dark:text-neutral-300 hover:bg-neutral-200/60 dark:hover:bg-white/8"
            aria-label={$t("common.menu")}
            aria-expanded={$sidebarOpen}
        >
            <Icon icon={$sidebarOpen ? "lucide:x" : "lucide:menu"} class="h-5 w-5" />
        </button>

        {#if voir("topbar_history")}
        <div class="hidden sm:flex items-center gap-0.5">
            {#each [
                { action: () => history.back(), icone: "heroicons:chevron-left", label: $t("profil.back") },
                { action: () => history.forward(), icone: "heroicons:chevron-right", label: $t("player.next") },
            ] as nav (nav.icone)}
                <button
                    type="button"
                    onclick={nav.action}
                    class="flex items-center justify-center w-8 h-8 rounded-lg cursor-pointer transition-colors
                           text-[#1a1c1a] dark:text-neutral-400 hover:text-black dark:hover:text-white hover:bg-[#e5e1d8] dark:hover:bg-white/8"
                    aria-label={nav.label}
                    title={nav.label}
                >
                    <Icon icon={nav.icone} class="h-5 w-5" />
                </button>
            {/each}
        </div>
        {/if}
        </div>

        <!-- La recherche passe avant le reste : nom du profil et « Ctrl K » cèdent d'abord. -->
        {#if voir("topbar_search")}
        <div class={centree ? "min-w-0" : "flex-1 min-w-40 max-w-140"}>
            <SearchAutocomplete />
        </div>
        {/if}

        <div class="{centree ? 'justify-self-end' : 'ml-auto'} shrink-0 flex items-center gap-1 md:gap-2">
            <!-- Boutons facultatifs : chacun se masque depuis Apparence › Boutons affichés. -->
            {#if voir("topbar_sleep")}<SleepTimerButton />{/if}
            {#if voir("topbar_mini")}
            <button
                type="button"
                class="hidden sm:flex items-center justify-center w-8 h-8 rounded-full cursor-pointer transition-colors
                       {$miniPlayerActive ? 'text-emerald-600 dark:text-emerald-400' : 'text-[#5e625d] dark:text-neutral-400 hover:text-[#1a1c1a] dark:hover:text-neutral-200 hover:bg-[#e5e1d8] dark:hover:bg-white/8'}"
                onclick={() => toggleMiniPlayer()}
                aria-label={$t("mini.enter")}
                aria-pressed={$miniPlayerActive}
                title={$t("mini.enter")}
            >
                <Icon icon="lucide:picture-in-picture-2" width="17" />
            </button>
            {/if}
            {#if voir("topbar_whats_new")}<span class="hidden sm:flex"><WhatsNewButton /></span>{/if}
            {#if voir("topbar_theme")}<span class="hidden sm:flex"><SwitchTheme /></span>{/if}
            <!-- Toujours là : il mène aux réglages, d'où tout se réaffiche. -->
            <ProfilSelectorInput />
        </div>
    </div>
</header>
