<script lang="ts">
    // Menus « … » de la bibliothèque et de « Fichier · Dossier », comme ceux de la 0.5
    // (LibraryZoneMenu, OpenZoneMenu) : emplacement des onglets en trois schémas, puis
    // « Modifier les tuiles » ou les onglets à interrupteur, et les raccourcis de la zone.
    import Icon from "@iconify/svelte";
    import { scale } from "svelte/transition";

    import { t } from "$lib/i18n/i18n";
    import { ONGLETS_CHOISISSABLES, type PlacementOnglets } from "$lib/config/libraryLayout";
    import type { LibraryTabKey } from "$lib/config/libraryTabs";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside, portal } from "$lib/utils/portal";

    type Raccourci = { icon: string; label: string; path: string };

    let {
        zone,
        x,
        y,
        placement,
        tabs,
        collapsed,
        shortcuts,
        onplacement,
        ontoggletab,
        onedittiles,
        onhideopen,
        oncollapse,
        onnavigate,
        onclose,
    }: {
        zone: "library" | "open";
        x: number;
        y: number;
        placement: PlacementOnglets;
        tabs: LibraryTabKey[];
        collapsed: boolean;
        /** Entrées vers une page (gérer, statistiques, audit…), avant « Réglages d'affichage ». */
        shortcuts: Raccourci[];
        onplacement: (p: PlacementOnglets) => void;
        ontoggletab: (k: LibraryTabKey) => void;
        onedittiles: () => void;
        onhideopen: () => void;
        /** Bouton du haut masqué : « Replier la barre latérale » passe ici (#89). */
        oncollapse?: () => void;
        onnavigate: (path: string) => void;
        onclose: () => void;
    } = $props();

    let el: HTMLElement | null = $state(null);
    let left = $state(0);
    let top = $state(0);

    $effect(() => {
        if (!el) return;
        const r = el.getBoundingClientRect();
        left = Math.max(8, Math.min(x - r.width, window.innerWidth - r.width - 8));
        top = y + r.height > window.innerHeight - 8 ? Math.max(8, y - r.height - 8) : y;
    });

    $effect(() => closeOnOutside(() => [el], onclose));

    function go(path: string) {
        onclose();
        onnavigate(path);
    }

    // Schéma de chaque emplacement : barre latérale (colonne) et / ou haut (bande).
    const PLACEMENTS: { valeur: PlacementOnglets; labelKey: string; cote: boolean; haut: boolean }[] = [
        { valeur: "sidebar", labelKey: "settings.library_tabs_sidebar", cote: true, haut: false },
        { valeur: "top", labelKey: "settings.library_tabs_top", cote: false, haut: true },
        { valeur: "both", labelKey: "settings.library_tabs_both", cote: true, haut: true },
    ];
    const dansLaBarre = $derived(placement !== "top" && !collapsed);
</script>

<div
    use:portal
    bind:this={el}
    role="menu"
    tabindex="-1"
    aria-label={zone === "open" ? $t("nav.open") : $t("sidebar.library_options")}
    class="sb-menu fixed z-[9999] w-66 max-h-[calc(100vh-16px)] overflow-y-auto p-1.5 rounded-2xl border backdrop-blur-xl
           shadow-xl shadow-black/10 dark:shadow-2xl dark:shadow-black/50
           bg-(--mn-bg) border-(--mn-bd) text-(--mn-tx)"
    style="left: {left || x}px; top: {top || y}px;"
    transition:scale={{ duration: motion(120), start: 0.97 }}
>
    <p class="px-2.5 pt-1.5 pb-2 text-[10px] font-semibold uppercase tracking-widest text-(--mn-mu)">{$t("settings.library_tabs")}</p>
    <div class="flex gap-1 px-1 pb-1">
        {#each PLACEMENTS as p (p.valeur)}
            {@const actif = placement === p.valeur}
            <button type="button" role="menuitemradio" aria-checked={actif} title={$t(p.labelKey)} onclick={() => onplacement(p.valeur)}
                    class="flex-1 flex flex-col items-center gap-1 py-1.5 rounded-lg cursor-pointer border transition-colors
                           {actif ? 'bg-emerald-500/10 border-emerald-500/30' : 'border-transparent hover:bg-(--mn-hover)'}">
                <span class="w-9 h-6 rounded flex gap-0.5 p-0.5 bg-(--mn-hover)">
                    <span class="w-1/4 h-full rounded-[2px] {p.cote ? 'bg-emerald-500/70' : 'bg-neutral-300 dark:bg-white/10'}"></span>
                    <span class="flex-1 flex flex-col gap-0.5">
                        <span class="h-1 rounded-[2px] {p.haut ? 'bg-emerald-500/70' : 'bg-neutral-300 dark:bg-white/10'}"></span>
                        <span class="flex-1 rounded-[2px] bg-neutral-200 dark:bg-white/4"></span>
                    </span>
                </span>
                <span class="text-[10px] leading-[14px] -my-0.5 {actif ? 'text-emerald-600 dark:text-emerald-400' : 'text-(--mn-mu)'}">{$t(p.labelKey)}</span>
            </button>
        {/each}
    </div>

    <div class="h-px mx-2 my-1.5 bg-(--mn-sep)" role="separator"></div>

    {#if dansLaBarre}
        <button type="button" role="menuitem" class="zm-row" onclick={() => { onclose(); onedittiles(); }}>
            <span class="zm-tile"><Icon icon="material-symbols:apps-rounded" width="15" /></span>
            <span class="flex-1 min-w-0">
                <span class="block text-[13px]">{$t("sidebar.edit_tiles")}</span>
                <span class="block text-[11px] leading-snug text-(--mn-mu)">{$t("sidebar.edit_tiles_note")}</span>
            </span>
        </button>
    {:else}
        <p class="px-2.5 pt-1.5 pb-2 text-[10px] font-semibold uppercase tracking-widest text-(--mn-mu)">{$t("settings.library_tabs_shown")}</p>
        {#each ONGLETS_CHOISISSABLES as o (o.key)}
            {@const on = tabs.includes(o.key)}
            {@const dernier = on && tabs.length === 1}
            <button type="button" role="menuitemcheckbox" aria-checked={on} class="zm-row py-1.5!" disabled={dernier}
                    title={dernier ? $t("settings.library_tabs_last") : undefined} onclick={() => ontoggletab(o.key)}>
                <span class="zm-tile transition-opacity" class:opacity-40={!on}><Icon icon={o.icon} width="13" /></span>
                <span class="flex-1 min-w-0 text-[13px] truncate" class:text-(--mn-mu)={!on}>{$t(o.labelKey)}</span>
                <span class="w-8 h-4.5 rounded-full shrink-0 relative transition-colors {on ? 'bg-emerald-500' : 'bg-neutral-300 dark:bg-neutral-700'}" class:opacity-50={dernier}>
                    <span class="absolute top-0.5 left-0.5 w-3.5 h-3.5 rounded-full bg-white shadow-sm transition-transform" class:translate-x-3.5={on}></span>
                </span>
            </button>
        {/each}
    {/if}

    {#if zone === "open"}
        <div class="h-px mx-2 my-1.5 bg-(--mn-sep)" role="separator"></div>
        <button type="button" role="menuitem" class="zm-row" onclick={() => { onclose(); onhideopen(); }}>
            <span class="zm-tile"><Icon icon="lucide:eye-off" width="13" /></span>
            <span class="flex-1 text-[13px]">{$t("sidebar.hide_open_buttons")}</span>
        </button>
        <p class="px-2.5 pt-1 pb-2 text-[11px] leading-snug text-(--mn-mu)">{$t("sidebar.hide_open_buttons_note")}</p>
        <div class="h-px mx-2 mb-1.5 bg-(--mn-sep)" role="separator"></div>
    {:else}
        <div class="h-px mx-2 my-1.5 bg-(--mn-sep)" role="separator"></div>
    {/if}

    {#if oncollapse}
        <button type="button" role="menuitem" class="zm-row" onclick={() => { onclose(); oncollapse(); }}>
            <span class="zm-tile"><Icon icon="material-symbols:left-panel-close-outline-rounded" width="15" /></span>
            <span class="flex-1 text-[13px]">{$t("sidebar.collapse_sidebar")}</span>
        </button>
    {/if}
    {#each shortcuts as s (s.path)}
        <button type="button" role="menuitem" class="zm-row" onclick={() => go(s.path)}>
            <span class="zm-tile"><Icon icon={s.icon} width="14" /></span>
            <span class="flex-1 text-[13px]">{s.label}</span>
            <Icon icon="lucide:chevron-right" width="13" class="shrink-0 text-(--mn-mu)" />
        </button>
    {/each}
    <button type="button" role="menuitem" class="zm-row" onclick={() => go("/account/settings/appearance")}>
        <span class="zm-tile"><Icon icon="lucide:sliders-horizontal" width="13" /></span>
        <span class="flex-1 text-[13px]">{$t("playlist.display_settings")}</span>
        <Icon icon="lucide:chevron-right" width="13" class="shrink-0 text-(--mn-mu)" />
    </button>
</div>

<style>
    .zm-row {
        width: 100%;
        display: flex;
        align-items: center;
        gap: 0.625rem;
        padding: 0.5rem;
        border-radius: 0.75rem;
        text-align: left;
        cursor: pointer;
        transition: background-color 0.1s;
    }
    .zm-row:hover:not(:disabled),
    .zm-row:focus-visible {
        background: var(--mn-hover);
        outline: none;
    }
    .zm-row:disabled {
        cursor: not-allowed;
    }
    .zm-tile {
        width: 1.75rem;
        height: 1.75rem;
        border-radius: 0.5rem;
        flex-shrink: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        border: 1px solid var(--mn-bd);
        background: var(--mn-hover);
        color: var(--mn-mu);
    }
</style>
