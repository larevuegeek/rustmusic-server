<script lang="ts">
    import { eventToBinding, isMac, resolveShortcuts } from "$lib/config/shortcuts";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    // Recherche de la barre du haut (repris de la 0.4) : suggestions au fil de la frappe
    // dans les bibliothèques du profil, au clavier comme à la souris. Ctrl K y mène.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";

    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import { player } from "$lib/stores/player/player.store";
    import { sidebarOpen } from "$lib/stores/ui/sidebar.store";
    import type { SearchResult, TrackListRow } from "$lib/types/response/library";

    let query = $state("");
    let results = $state<SearchResult[]>([]);
    let loading = $state(false);
    let showDropdown = $state(false);
    let selectedIndex = $state(-1);
    let input = $state<HTMLInputElement>();
    let debounceTimer: ReturnType<typeof setTimeout> | null = null;

    // Pas de recherche différée après la disparition du champ.
    $effect(() => () => {
        if (debounceTimer) clearTimeout(debounceTimer);
    });

    function handleInput() {
        if (debounceTimer) clearTimeout(debounceTimer);
        if (query.trim().length < 2) {
            results = [];
            showDropdown = false;
            return;
        }
        debounceTimer = setTimeout(doSearch, 200);
    }

    async function doSearch() {
        const demande = query;
        if (demande.trim().length < 2) return;
        loading = true;
        const { result } = await sendJson<SearchResult[]>(`/api/libraries/search?q=${encodeURIComponent(demande)}&limit=10`);
        // Champ modifié ou vidé pendant la recherche : ce résultat n'est plus le bon.
        if (demande !== query) return;
        loading = false;
        results = result?.data ?? [];
        showDropdown = results.length > 0;
        selectedIndex = -1;
    }

    /** Tous les résultats : la page de recherche (0.4), par type. */
    function seeAll() {
        goto(`/search?q=${encodeURIComponent(query.trim())}`);
        close();
    }

    function handleKeydown(e: KeyboardEvent) {
        if (e.key === "Escape") {
            close();
            input?.blur();
            return;
        }
        if (e.key === "Enter" && !showDropdown && query.trim().length >= 2) {
            e.preventDefault();
            seeAll();
            return;
        }
        if (!showDropdown) return;
        if (e.key === "ArrowDown") {
            e.preventDefault();
            selectedIndex = Math.min(selectedIndex + 1, results.length - 1);
        } else if (e.key === "ArrowUp") {
            e.preventDefault();
            selectedIndex = Math.max(selectedIndex - 1, -1);
        } else if (e.key === "Enter") {
            e.preventDefault();
            if (selectedIndex >= 0) handleResultClick(results[selectedIndex]);
            else seeAll();
        }
    }

    async function handleResultClick(result: SearchResult) {
        close();
        const lib = result.library_id;
        if (result.result_type === "track" && result.path) {
            // Seuls les morceaux de la liste entrent dans la file.
            const paths = results.filter((r) => r.result_type === "track" && r.path).map((r) => r.path as string);
            const { result: rows } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths });
            const tracks = rows?.data ?? [];
            const index = tracks.findIndex((tr) => tr.path === result.path);
            if (tracks.length) player.playList(tracks, Math.max(0, index), lib);
        } else if (result.result_type === "album" && lib) {
            goto(`/library/${lib}/albums/${result.id}`);
        } else if (result.result_type === "artist" && lib) {
            goto(`/library/${lib}/artists/${result.id}`);
        } else if (result.result_type === "composer" && lib) {
            goto(`/library/${lib}/composers?name=${encodeURIComponent(result.title)}`);
        } else if (result.result_type === "playlist") {
            goto(`/playlist/${result.id}`);
        }
    }

    function close() {
        showDropdown = false;
        selectedIndex = -1;
        sidebarOpen.set(false);
    }

    function handleFocus() {
        if (results.length > 0 && query.trim().length >= 2) showDropdown = true;
    }

    function handleBlur() {
        // Petit délai pour permettre le clic sur un résultat
        setTimeout(() => (showDropdown = false), 200);
    }

    const ICONS: Record<string, string> = {
        track: "lucide:music",
        album: "lucide:disc-album",
        artist: "lucide:mic-2",
        composer: "material-symbols:stylus-note-rounded",
        playlist: "lucide:list-music",
    };
    const LABELS: Record<string, string> = {
        track: "track_view.kicker",
        album: "sidebar.album",
        artist: "sidebar.artist",
        composer: "composers_view.kicker",
        playlist: "sidebar.playlist",
    };

    // Touche de la recherche, réglable (Réglages › Raccourcis) ; Ctrl K (⌘ K) d'origine.
    const toucheRecherche = $derived(resolveShortcuts($settingsStore.shortcuts).search);
    const raccourci = $derived(
        (toucheRecherche[0] ?? "")
            .split("+")
            .map((p) => (p === "Mod" ? (isMac() ? "⌘" : "Ctrl") : p === "Space" ? "␣" : p))
            .join(" "),
    );

    // Le champ prend le focus, où qu'on soit.
    function onWindowKey(e: KeyboardEvent) {
        const binding = eventToBinding(e);
        if (binding && toucheRecherche.includes(binding)) {
            e.preventDefault();
            input?.focus();
            input?.select();
        }
    }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="relative w-full">
    <div
        class="group relative flex items-center gap-2.5 h-9 pl-3 pr-1.5 rounded-[10px] border transition-[background-color,border-color,box-shadow] duration-150
               bg-white border-(--c-bord) hover:border-(--c-bord2)
               focus-within:border-emerald-500/60 focus-within:shadow-[0_0_0_3px_rgba(34,197,94,0.14)]
               dark:bg-[#131715] dark:border-[#1f2522] dark:hover:border-[#2e3632]
               dark:focus-within:bg-[#151a17] dark:focus-within:border-emerald-500/50 dark:focus-within:shadow-[0_0_0_3px_rgba(34,197,94,0.12)]"
    >
        {#if loading}
            <Icon icon="lucide:loader-2" class="h-4 w-4 shrink-0 animate-spin text-green-500" />
        {:else}
            <Icon icon="mynaui:search" class="h-4 w-4 shrink-0 transition-colors text-[#5e625d] dark:text-[#8b948f] group-focus-within:text-emerald-500" />
        {/if}

        <input
            bind:this={input}
            type="search"
            bind:value={query}
            oninput={handleInput}
            onkeydown={handleKeydown}
            onfocus={handleFocus}
            onblur={handleBlur}
            class="w-full p-0 border-0 bg-transparent outline-none focus:ring-0 text-[13px] text-[#1a1c1a] placeholder:text-[#6f736d] dark:text-neutral-100 dark:placeholder:text-[#8b948f]"
            placeholder={$t("search.placeholder")}
            aria-label={$t("search.placeholder")}
            autocomplete="off"
            spellcheck="false"
            role="combobox"
            aria-expanded={showDropdown}
            aria-controls="recherche-suggestions"
        />
        <!-- Le raccourci existe : on le montre tant que le champ est vide. -->
        {#if !query}
            <kbd class="hidden lg:inline-flex group-focus-within:hidden shrink-0 items-center h-5.5 px-1.5 rounded-md border pointer-events-none
                        font-mono text-[10.5px] leading-none text-[#5e625d] dark:text-[#8b948f] border-(--c-bord) dark:border-[#2e3632] bg-(--c-kbd) dark:bg-[#0b0d0c]">{raccourci}</kbd>
        {/if}
    </div>

    {#if showDropdown}
        <div id="recherche-suggestions" role="listbox" class="sb-menu absolute top-full left-0 right-0 mt-2 z-50 bg-white dark:bg-neutral-900 border border-neutral-200/60 dark:border-white/10
                    rounded-xl shadow-2xl shadow-black/20 overflow-hidden max-h-100 overflow-y-auto">
            {#each results as result, i (result.result_type + result.id)}
                <div
                    role="option"
                    tabindex="-1"
                    aria-selected={i === selectedIndex}
                    onkeydown={(e) => { if (e.key === "Enter") handleResultClick(result); }}
                    class="w-full flex items-center gap-3 px-4 py-2.5 text-left cursor-pointer transition-colors duration-100
                           {i === selectedIndex ? 'bg-green-500/10 dark:bg-green-500/15' : 'hover:bg-neutral-50 dark:hover:bg-white/5'}"
                    onclick={() => handleResultClick(result)}
                    onmouseenter={() => (selectedIndex = i)}
                >
                    {#if result.thumbnail_path}
                        <CoverImg path={result.thumbnail_path} alt="" class="w-10 h-10 rounded-lg shrink-0" />
                    {:else}
                        <div class="w-10 h-10 rounded-lg shrink-0 flex items-center justify-center bg-neutral-100 dark:bg-neutral-800">
                            <Icon icon={ICONS[result.result_type] ?? "lucide:search"} width="16" class="text-neutral-400" />
                        </div>
                    {/if}
                    <div class="flex-1 min-w-0">
                        <p class="text-sm font-medium text-neutral-800 dark:text-neutral-200 truncate">{result.title}</p>
                        {#if result.subtitle}<p class="text-xs text-neutral-500 dark:text-neutral-400 truncate">{result.subtitle}</p>{/if}
                    </div>
                    {#if LABELS[result.result_type]}
                        <span class="text-[9px] uppercase tracking-wider font-semibold px-1.5 py-0.5 rounded bg-neutral-100 dark:bg-white/5 text-neutral-500 shrink-0">
                            {$t(LABELS[result.result_type])}
                        </span>
                    {/if}
                </div>
            {/each}

            <button
                type="button"
                class="w-full flex items-center justify-center gap-2 px-4 py-2.5 text-xs text-green-700 dark:text-green-400 font-medium border-t border-neutral-200/60 dark:border-white/5 hover:bg-green-500/5 cursor-pointer transition-colors"
                onclick={seeAll}
            >
                <Icon icon="lucide:search" width="12" />
                {$t("search.see_all")}
            </button>
        </div>
    {/if}
</div>
