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
    import { forget, fromResult, historySize, parseHistory, remember, serializeHistory, type HistoryEntry } from "$lib/utils/searchHistory";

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

    // ─── Recherches récentes : champ vide et actif, les derniers éléments ouverts ───
    // Réglages › Apparence › Recherche : combien on en garde (0 = aucun) et sous quelle forme.
    const tailleHisto = $derived(historySize($settingsStore.search_history_size));
    const vignettes = $derived($settingsStore.search_history_view === "tiles");
    const historique = $derived(tailleHisto ? parseHistory($settingsStore.search_history).slice(0, tailleHisto) : []);
    let showHistory = $state(false);
    const ouvrirHistorique = () => {
        showHistory = historique.length > 0;
        selectedIndex = -1;
    };

    /** Un élément ouvert depuis la recherche (résultat ou historique) passe en tête. */
    function retenir(entry: HistoryEntry) {
        if (tailleHisto) settingsStore.set("search_history", serializeHistory(remember(historique, entry, tailleHisto)));
    }
    function retirer(entry: HistoryEntry) {
        const reste = forget(historique, entry);
        settingsStore.set("search_history", serializeHistory(reste));
        selectedIndex = Math.min(selectedIndex, reste.length - 1);
        if (!reste.length) showHistory = false;
    }
    function toutEffacer() {
        settingsStore.set("search_history", "[]");
        showHistory = false;
    }

    async function ouvrirEntree(entry: HistoryEntry) {
        retenir(entry);
        // Le clic n'a pas retiré le focus du champ : le rendre, pour qu'un clic le rouvre.
        input?.blur();
        if (entry.type === "track") {
            close();
            // Le morceau seul : la liste de résultats d'origine n'existe plus.
            const { result: rows } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths: entry.path ? [entry.path] : [] });
            const tracks = rows?.data ?? [];
            if (tracks.length) player.playList(tracks, 0, entry.library ?? null);
            else settingsStore.set("search_history", serializeHistory(forget(historique, entry)));
            return;
        }
        ouvrir(entry.type, entry.id, entry.title, entry.library ?? null);
    }

    /** Les liens de la ligne : artiste, album et année d'un morceau ; artiste et année d'un album. */
    type Lien = { text: string; href: string | null };
    function liens(e: HistoryEntry): Lien[] {
        const lib = e.library;
        const artiste: Lien | null = e.artist ? { text: e.artist, href: e.artist_id && lib ? `/library/${lib}/artists/${e.artist_id}` : null } : null;
        const annee: Lien | null = e.year ? { text: String(e.year), href: lib ? `/library/${lib}/years?year=${e.year}` : null } : null;
        if (e.type === "track") {
            const album: Lien | null = e.album ? { text: e.album, href: e.album_id && lib ? `/library/${lib}/albums/${e.album_id}` : null } : null;
            const l = [artiste, album, annee].filter((x): x is Lien => !!x);
            return l.length ? l : e.subtitle ? [{ text: e.subtitle, href: null }] : [];
        }
        if (e.type === "album") {
            const l = [artiste ?? (e.subtitle ? { text: e.subtitle, href: null } : null), annee].filter((x): x is Lien => !!x);
            return l;
        }
        return e.subtitle ? [{ text: e.subtitle, href: null }] : [];
    }
    function suivreLien(ev: MouseEvent) {
        // Le lien mène ailleurs que la ligne : elle ne s'ouvre pas en plus.
        ev.stopPropagation();
        close();
        input?.blur();
    }

    function handleInput() {
        if (debounceTimer) clearTimeout(debounceTimer);
        if (query.trim().length < 2) {
            results = [];
            showDropdown = false;
            if (!query) ouvrirHistorique();
            else showHistory = false;
            return;
        }
        showHistory = false;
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
        if (showHistory && !query) {
            const n = historique.length;
            // Vignettes : ← → d'une à l'autre, ↑ ↓ d'une rangée (5) ; liste : ↑ ↓.
            const pas = vignettes ? { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 5, ArrowUp: -5 } : { ArrowDown: 1, ArrowUp: -1 };
            const d = pas[e.key as keyof typeof pas];
            if (d) {
                e.preventDefault();
                selectedIndex = selectedIndex < 0 ? (d > 0 ? 0 : -1) : Math.max(-1, Math.min(n - 1, selectedIndex + d));
            } else if (e.key === "Enter" && selectedIndex >= 0) {
                e.preventDefault();
                ouvrirEntree(historique[selectedIndex]);
            } else if (e.key === "Delete" && selectedIndex >= 0) {
                e.preventDefault();
                retirer(historique[selectedIndex]);
            }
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
        retenir(fromResult(result));
        const lib = result.library_id;
        if (result.result_type === "track" && result.path) {
            // Seuls les morceaux de la liste entrent dans la file.
            const paths = results.filter((r) => r.result_type === "track" && r.path).map((r) => r.path as string);
            const { result: rows } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths });
            const tracks = rows?.data ?? [];
            const index = tracks.findIndex((tr) => tr.path === result.path);
            if (tracks.length) player.playList(tracks, Math.max(0, index), lib);
        } else ouvrir(result.result_type, result.id, result.title, lib);
    }

    /** La page d'un album, d'un artiste, d'un compositeur ou d'une playlist. */
    function ouvrir(type: string, id: string, title: string, lib: number | null) {
        close();
        if (type === "album" && lib) goto(`/library/${lib}/albums/${id}`);
        else if (type === "artist" && lib) goto(`/library/${lib}/artists/${id}`);
        else if (type === "composer" && lib) goto(`/library/${lib}/composers?name=${encodeURIComponent(title)}`);
        else if (type === "playlist") goto(`/playlist/${id}`);
    }

    function close() {
        showDropdown = false;
        showHistory = false;
        selectedIndex = -1;
        sidebarOpen.set(false);
    }

    function handleFocus() {
        if (results.length > 0 && query.trim().length >= 2) showDropdown = true;
        else if (!query) ouvrirHistorique();
    }

    function handleBlur() {
        // Petit délai pour permettre le clic sur un résultat
        setTimeout(() => {
            showDropdown = false;
            showHistory = false;
        }, 200);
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

<!-- Pochette carrée, artiste et compositeur en cercle ; sans image, l'icône du type. -->
{#snippet vignette(entry: HistoryEntry, taille: string)}
    {@const rond = entry.type === "artist" || entry.type === "composer"}
    {#if entry.image}
        <CoverImg path={entry.image} alt="" class="{taille} shrink-0 {rond ? 'rounded-full' : 'rounded-lg'}" />
    {:else}
        <div class="{taille} shrink-0 flex items-center justify-center bg-neutral-100 dark:bg-neutral-800 {rond ? 'rounded-full' : 'rounded-lg'}">
            <Icon icon={ICONS[entry.type] ?? "lucide:search"} width="16" class="text-neutral-400" />
        </div>
    {/if}
{/snippet}

<!-- Sous le titre : le type (historique), puis artiste, album et année, chacun vers sa page. -->
{#snippet meta(entry: HistoryEntry, type: boolean)}
    {@const parts = liens(entry)}
    {@const libelle = type && LABELS[entry.type] ? $t(LABELS[entry.type]) : null}
    {#if libelle || parts.length}
        <p class="text-xs text-neutral-500 dark:text-neutral-400 truncate">
            {#if libelle}{libelle}{/if}
            {#each parts as part, i (i)}
                {#if i > 0 || libelle}<span aria-hidden="true"> · </span>{/if}
                {#if part.href}
                    <a href={part.href} onclick={suivreLien} class="hover:underline underline-offset-2 hover:text-neutral-800 dark:hover:text-neutral-200">{part.text}</a>
                {:else}{part.text}{/if}
            {/each}
        </p>
    {/if}
{/snippet}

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
            aria-expanded={showDropdown || showHistory}
            aria-controls={showHistory ? "recherche-recents" : "recherche-suggestions"}
        />
        <!-- Le raccourci existe : on le montre tant que le champ est vide. -->
        {#if !query}
            <kbd class="hidden lg:inline-flex group-focus-within:hidden shrink-0 items-center h-5.5 px-1.5 rounded-md border pointer-events-none
                        font-mono text-[10.5px] leading-none text-[#5e625d] dark:text-[#8b948f] border-(--c-bord) dark:border-[#2e3632] bg-(--c-kbd) dark:bg-[#0b0d0c]">{raccourci}</kbd>
        {/if}
    </div>

    {#if showHistory && !showDropdown && historique.length}
        <!-- Le clic garde le focus dans le champ : la croix ne ferme pas la liste. -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div id="recherche-recents" class="sb-menu absolute top-full left-0 right-0 mt-2 z-50 bg-white dark:bg-neutral-900 border border-neutral-200/60 dark:border-white/10
                    rounded-xl shadow-2xl shadow-black/20 overflow-hidden" onmousedown={(e) => e.preventDefault()}>
            <div class="flex items-center justify-between pl-4 pr-2.5 pt-2.5 pb-0.5">
                <p class="text-[10.5px] font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">{$t("search.recent")}</p>
                <button type="button" onclick={toutEffacer}
                        class="h-6.5 px-2 rounded-md text-xs font-semibold cursor-pointer transition-colors text-neutral-600 dark:text-neutral-400 hover:bg-neutral-100 dark:hover:bg-white/5 hover:text-neutral-900 dark:hover:text-neutral-100">
                    {$t("search.clear_recent")}
                </button>
            </div>

            {#if vignettes}
                <div role="listbox" aria-label={$t("search.recent")} class="grid grid-cols-5 gap-1.5 px-3 pt-2 pb-3.5 max-h-100 overflow-y-auto">
                    {#each historique as entry, i (entry.type + entry.id + (entry.library ?? ""))}
                        {@const choisi = i === selectedIndex}
                        {@const sous = liens(entry)[0]}
                        <div role="option" tabindex="-1" aria-selected={choisi} onclick={() => ouvrirEntree(entry)} onkeydown={(e) => { if (e.key === "Enter") ouvrirEntree(entry); }}
                             onmouseenter={() => (selectedIndex = i)}
                             class="group/tuile relative min-w-0 px-1.5 py-2 rounded-[10px] text-center cursor-pointer transition-colors {choisi ? 'bg-green-500/10 dark:bg-green-500/15' : ''}">
                            {@render vignette(entry, "w-18 h-18 mx-auto mb-1.75")}
                            <p class="text-[12.5px] font-semibold text-neutral-800 dark:text-neutral-200 truncate" title={entry.title}>{entry.title}</p>
                            <p class="text-[11px] text-neutral-500 dark:text-neutral-400 truncate">
                                {#if (entry.type === "track" || entry.type === "album") && sous}
                                    {#if sous.href}<a href={sous.href} onclick={suivreLien} class="hover:underline underline-offset-2 hover:text-neutral-800 dark:hover:text-neutral-200">{sous.text}</a>{:else}{sous.text}{/if}
                                {:else if LABELS[entry.type]}{$t(LABELS[entry.type])}{/if}
                            </p>
                            <button type="button" onclick={(e) => { e.stopPropagation(); retirer(entry); }} aria-label={$t("search.remove_recent", { t: entry.title })} title={$t("search.remove_recent", { t: entry.title })}
                                    class="absolute top-0.5 right-0.5 w-5.5 h-5.5 rounded-full flex items-center justify-center cursor-pointer border shadow-md transition-opacity
                                           bg-white border-neutral-200 text-neutral-600 hover:text-neutral-900 dark:bg-neutral-900 dark:border-white/10 dark:text-neutral-400 dark:hover:text-neutral-100
                                           {choisi ? 'opacity-100' : 'opacity-0 group-hover/tuile:opacity-100 focus-visible:opacity-100'}">
                                <Icon icon="material-symbols:close-rounded" width="13" />
                            </button>
                        </div>
                    {/each}
                </div>
            {:else}
                <div role="listbox" aria-label={$t("search.recent")} class="pt-1 max-h-100 overflow-y-auto">
                    {#each historique as entry, i (entry.type + entry.id + (entry.library ?? ""))}
                        {@const choisi = i === selectedIndex}
                        <div role="option" tabindex="-1" aria-selected={choisi} onclick={() => ouvrirEntree(entry)} onkeydown={(e) => { if (e.key === "Enter") ouvrirEntree(entry); }}
                             onmouseenter={() => (selectedIndex = i)}
                             class="group/ligne flex items-center gap-3 px-4 py-2.5 cursor-pointer transition-colors {choisi ? 'bg-green-500/10 dark:bg-green-500/15' : ''}">
                            {@render vignette(entry, "w-10 h-10")}
                            <div class="flex-1 min-w-0">
                                <p class="text-sm font-medium text-neutral-800 dark:text-neutral-200 truncate">{entry.title}</p>
                                {@render meta(entry, true)}
                            </div>
                            <button type="button" onclick={(e) => { e.stopPropagation(); retirer(entry); }} aria-label={$t("search.remove_recent", { t: entry.title })} title={$t("search.remove_recent", { t: entry.title })}
                                    class="w-7 h-7 shrink-0 rounded-md flex items-center justify-center cursor-pointer transition-opacity
                                           bg-black/6 dark:bg-white/8 text-neutral-600 dark:text-neutral-400 hover:text-neutral-900 dark:hover:text-neutral-100
                                           {choisi ? 'opacity-100' : 'opacity-0 group-hover/ligne:opacity-100 focus-visible:opacity-100'}">
                                <Icon icon="material-symbols:close-rounded" width="15" />
                            </button>
                        </div>
                    {/each}
                </div>
            {/if}

            <div class="flex items-center gap-3.5 px-4 py-2 border-t border-neutral-200/60 dark:border-white/5 text-[11px] text-neutral-500 dark:text-neutral-400">
                {#each [[vignettes ? "← →" : "↑ ↓", "search.hint_browse"], [$t("search.key_enter"), "search.hint_open"], [$t("search.key_delete"), "search.hint_remove"]] as [touche, aide] (aide)}
                    <span><kbd class="inline-block mr-1.25 px-1.25 py-px rounded-[5px] border border-neutral-300 dark:border-[#2e3632] font-mono text-[10px] text-neutral-600 dark:text-neutral-300">{touche}</kbd>{$t(aide)}</span>
                {/each}
            </div>
        </div>
    {/if}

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
                        {@render meta(fromResult(result), false)}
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
