<script lang="ts">
    // Choix de la bibliothèque ouverte (repris de la 0.4) : la liste du profil, chacune avec
    // son menu « … » (voir, gérer, statistiques, par défaut, rescanner), et une nouvelle.
    import Icon from "@iconify/svelte";
    import { goto, invalidateAll } from "$app/navigation";
    import { page } from "$app/state";
    import { scale } from "svelte/transition";

    import { lang, t, tc } from "$lib/i18n/i18n";
    import { sendOrToast } from "$lib/api/notify";
    import AddLibraryForm from "$lib/components/library/AddLibraryForm.svelte";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { Library } from "$lib/types/response/library";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside, portal } from "$lib/utils/portal";
    import SidebarMenu, { type MenuItem } from "./SidebarMenu.svelte";

    let { libraries, active, isAdmin, replie = false }: { libraries: Library[]; active: Library | null; isAdmin: boolean; replie?: boolean } = $props();

    const ICONE = "material-symbols:hard-drive-outline";

    let isOpen = $state(false);
    let selectorEl: HTMLElement | null = $state(null);
    let dropdownEl: HTMLElement | null = $state(null);
    let position = $state("");
    let gestion = $state<{ library: Library; x: number; y: number } | null>(null);

    const titres = (n: number) => ($tc(n, "home.track_one", "home.tracks_n", { n: n.toLocaleString($lang) }));
    const sousTitre = $derived.by(() => {
        if (!active) return "";
        const nb = libraries.length;
        return nb > 1 ? `${titres(active.total_tracks)} · ${$tc(nb, "sidebar.libraries_n", "sidebar.libraries_n", { n: String(nb) })}` : titres(active.total_tracks);
    });

    // Porté dans `body` : la barre défile et, repliée, rognerait le menu.
    function toggleDropdown() {
        if (!isOpen && selectorEl) {
            const r = selectorEl.getBoundingClientRect();
            position = replie
                ? `left: ${r.right + 8}px; top: ${r.top}px; width: 272px;`
                : `left: ${r.left}px; top: ${r.bottom + 6}px; width: ${Math.max(r.width, 248)}px;`;
        }
        isOpen = !isOpen;
    }

    /** Même section dans la nouvelle bibliothèque, sinon son accueil. */
    function select(library: Library) {
        isOpen = false;
        sidebarOpen.set(false);
        const match = page.url.pathname.match(/^\/library\/\d+\/([a-z]+)/);
        goto(`/library/${library.id}/${match ? match[1] : "tracks"}`);
    }

    function create() {
        isOpen = false;
        popinStore.open($t("library.create_library"), AddLibraryForm, {}, { size: "lg", icon: "lucide:library" });
    }

    function openManage(library: Library, e: MouseEvent) {
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        gestion = { library, x: r.right + 6, y: r.top };
    }

    function manageItems(library: Library): MenuItem[] {
        const go = (path: string) => () => {
            isOpen = false;
            sidebarOpen.set(false);
            goto(path);
        };
        return [
            { icon: "material-symbols:arrow-forward-rounded", label: $t("selector.view"), action: go(`/library/${library.id}/tracks`) },
            { icon: "material-symbols:tune-rounded", label: $t("library_head.manage"), action: go(`/library/${library.id}/manage`) },
            { icon: "material-symbols:bar-chart-rounded", label: $t("stats.title"), action: go(`/library/${library.id}/stats`) },
            null,
            {
                icon: "material-symbols:keep-outline-rounded",
                label: $t("selector.set_default"),
                hint: $t("selector.default_hint"),
                checked: library.is_default,
                action: async () => {
                    await sendOrToast(`/api/libraries/${library.id}/default`, "PUT");
                    await invalidateAll();
                },
            },
            {
                icon: "material-symbols:refresh-rounded",
                label: $t("sidebar.rescan_title"),
                disabled: $libraryStore.isImporting,
                action: async () => {
                    await sendOrToast(`/api/libraries/${library.id}/scan`, "POST");
                    libraryStore.refresh();
                },
            },
        ];
    }

    $effect(() => {
        if (!isOpen) return;
        return closeOnOutside(() => [selectorEl, dropdownEl, ...document.querySelectorAll("[role=menu]")], () => {
            if (!gestion) isOpen = false;
        });
    });
</script>

<div class="relative {replie ? 'flex-none' : 'flex-1 min-w-0'}" bind:this={selectorEl}>
    <button
        type="button"
        class="flex items-center gap-2.5 w-full rounded-xl cursor-pointer transition-colors bg-(--sb-s1) border border-(--sb-bd) hover:border-(--sb-bd2)
               {replie ? 'p-1.75' : 'py-2 pr-1.5 pl-2'}"
        onclick={toggleDropdown}
        aria-expanded={isOpen}
        title={$t("sidebar.change_library")}
    >
        <span class="relative w-9 h-9 rounded-[9px] shrink-0 flex items-center justify-center bg-(--sb-gbg) text-(--sb-g)">
            <Icon icon={ICONE} width="20" class="sb-icone" />
            {#if $libraryStore.isImporting}
                <span class="absolute -top-0.5 -right-0.5 w-2 h-2 rounded-full bg-amber-400 ring-2 ring-(--sb-s1) animate-pulse motion-reduce:animate-none"></span>
            {/if}
        </span>

        {#if !replie}
            <span class="flex-1 flex flex-col gap-px min-w-0 text-left">
                {#if active}
                    <b class="text-sm font-bold truncate text-(--sb-tx)">{active.name}</b>
                    <small class="text-xs truncate text-(--sb-mu)">{sousTitre}</small>
                {:else}
                    <small class="text-xs text-(--sb-mu)">{$t("selector.no_library")}</small>
                {/if}
            </span>
            <Icon icon="material-symbols:unfold-more-rounded" width="18" class="shrink-0 text-(--sb-tx2)" />
        {/if}
    </button>

    {#if isOpen}
        <div use:portal bind:this={dropdownEl} class="fixed z-[9999]" style={position} transition:scale={{ duration: motion(120), start: 0.97 }}>
            <div class="sb-menu rounded-xl border overflow-hidden bg-(--mn-bg) border-(--mn-bd) text-(--mn-tx) backdrop-blur-xl shadow-xl shadow-black/10 dark:shadow-black/40">
                <div class="px-3 pt-3 pb-2">
                    <span class="text-[10px] font-semibold uppercase tracking-widest text-(--mn-mu)">{$t("selector.libraries")}</span>
                </div>

                <div class="max-h-64 overflow-y-auto scrollbar-app px-1.5">
                    {#each libraries as library (library.id)}
                        {@const isActive = library.id === active?.id}
                        <!-- Deux boutons côte à côte : sélectionner, et ⋯ pour gérer (un bouton dans un bouton n'est pas du HTML valide). -->
                        <div class="w-full flex items-center gap-1 pr-1 rounded-lg transition-all duration-150 {isActive ? 'bg-green-500/10' : 'hover:bg-(--mn-hover)'}">
                            <button type="button" class="flex-1 min-w-0 flex items-center gap-2.5 px-2.5 py-2 cursor-pointer" onclick={() => select(library)}>
                                <span class="relative w-7 h-7 rounded-md shrink-0 flex items-center justify-center
                                             {isActive ? 'bg-green-500/20 text-green-600 dark:text-green-400' : 'bg-neutral-100 dark:bg-neutral-800 text-neutral-500'}">
                                    {#if isActive}
                                        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"><path d="m4.5 12.75 6 6 9-13.5" /></svg>
                                    {:else}
                                        <Icon icon={ICONE} width="14" />
                                    {/if}
                                </span>
                                <span class="flex-1 min-w-0 text-left">
                                    <span class="flex items-center gap-1.5 min-w-0">
                                        <span class="text-[13px] font-medium truncate {isActive ? 'text-green-700 dark:text-green-400' : ''}">{library.name}</span>
                                        {#if library.is_default}
                                            <span title={$t("selector.default_hint")}
                                                  class="shrink-0 flex items-center gap-0.5 px-1 py-px rounded text-[9px] font-semibold uppercase tracking-wide bg-green-500/15 text-green-700 dark:text-green-400">
                                                <Icon icon="lucide:pin" width="9" />{$t("selector.default")}
                                            </span>
                                        {/if}
                                    </span>
                                    <span class="block text-[10px] truncate text-(--mn-mu)">{titres(library.total_tracks)} · {library.total_albums} {$t("library.albums").toLowerCase()}</span>
                                </span>
                            </button>
                            <button
                                type="button"
                                title={$t("library_head.manage")}
                                aria-label={$t("library_head.manage")}
                                aria-expanded={gestion?.library.id === library.id}
                                class="shrink-0 w-7 h-7 rounded-md flex items-center justify-center cursor-pointer transition-colors text-(--mn-mu) hover:text-(--mn-tx) hover:bg-(--mn-hover)"
                                onclick={(e) => openManage(library, e)}
                            >
                                <Icon icon="material-symbols:more-horiz" width="16" />
                            </button>
                        </div>
                    {:else}
                        <div class="px-3 py-6 text-center">
                            <div class="w-10 h-10 rounded-xl mx-auto mb-2 bg-green-500/10 flex items-center justify-center">
                                <Icon icon="lucide:library" width="16" class="text-green-500/60" />
                            </div>
                            <p class="text-xs text-(--mn-mu)">{$t("selector.no_library")}</p>
                        </div>
                    {/each}
                </div>

                <div class="p-1.5 mt-1.5 border-t border-(--mn-sep) flex gap-1">
                    {#if active}
                        <button type="button" class="flex-1 flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium cursor-pointer transition-all duration-150 text-(--mn-mu) hover:bg-(--mn-hover)"
                                onclick={() => { isOpen = false; goto(`/library/${active.id}/tracks`); }}>
                            <Icon icon="lucide:arrow-right" width="12" />{$t("selector.view")}
                        </button>
                    {/if}
                    {#if isAdmin}
                        <button type="button" class="flex-1 flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg text-xs font-medium cursor-pointer transition-all duration-150 text-green-700 dark:text-green-400 hover:bg-green-500/10"
                                onclick={create}>
                            <Icon icon="lucide:plus" width="12" />{$t("selector.new")}
                        </button>
                    {/if}
                </div>
            </div>
        </div>
    {/if}
</div>

{#if gestion}
    <SidebarMenu x={gestion.x} y={gestion.y} title={gestion.library.name} items={manageItems(gestion.library)} onclose={() => (gestion = null)} />
{/if}
