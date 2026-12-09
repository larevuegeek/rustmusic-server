<script lang="ts">
    // Paroles du morceau en cours : panneau glissé depuis la droite, sur la pochette floutée
    // (repris de la 0.4). Synchronisées (LRC) en karaoké, sinon le texte ; traductions
    // posées à côté du fichier (Titre.en.lrc…), au choix.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import NowPlayingCard from "$lib/components/player/NowPlayingCard.svelte";
    import { player, playerTime } from "$lib/stores/player/player.store";
    import { lyricsPanelOpened, closeLyricsPanel } from "$lib/stores/ui/panels.store";
    import type { Lyrics } from "$lib/types/response/tags";
    import { activeLine, activeWord, LYRICS_SOURCES, lyricsFileShown, parseLrc } from "$lib/utils/lrc";
    import { autosaveLyrics, saveLyrics, type LyricsSaved } from "$lib/api/lyrics";
    import { settingsStore } from "$lib/stores/settings/settings.store";
    import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { coverUrl } from "$lib/utils/cover";
    import { downloadText, lyricsFileName, lyricsText } from "$lib/utils/lyricsExport";
    import LyricsPrintPopin from "$lib/components/player/LyricsPrintPopin.svelte";

    type Status = "idle" | "loading" | "ready" | "empty" | "error";

    let status = $state<Status>("idle");
    let lyrics = $state<Lyrics | null>(null);
    let error = $state<string | null>(null);
    let isRefreshing = $state(false);
    let isSaving = $state(false);

    const track = $derived($player.media ? null : ($player.queue[$player.index] ?? null));
    const pathFile = $derived(track?.path ?? null);

    // Mot à mot (Lyricsfile) quand il y en a et que le profil ne l'a pas coupé
    const wordLines = $derived(lyrics?.word_lines ?? []);
    const wordMode = $derived(wordLines.length > 0 && $settingsStore.lyrics_word_sync !== "false");
    // Fichier posé à côté réellement lu, nommé dans le badge (« fichier .lyricsfile.yaml »).
    const fichierLu = $derived(lyrics ? lyricsFileShown(lyrics, wordMode) : null);
    const lines = $derived(wordMode ? wordLines.map((l) => ({ time: l.start_ms / 1000, text: l.text })) : parseLrc(lyrics?.synced));
    const activeIndex = $derived(lines.length > 0 ? activeLine(lines, $playerTime.position) : -1);

    // La position n'arrive que quatre fois par seconde : entre deux, une horloge à la
    // fréquence de l'écran fait avancer le mot chanté (une seconde d'avance au plus).
    let clockMs = $state(0);
    $effect(() => {
        if (!wordMode || !$lyricsPanelOpened) return;
        const base = $playerTime.position;
        const since = performance.now();
        const playing = $player.playing;
        let raf = 0;
        const tick = () => {
            clockMs = (base + (playing ? Math.min((performance.now() - since) / 1000, 1) : 0)) * 1000;
            raf = requestAnimationFrame(tick);
        };
        tick();
        return () => cancelAnimationFrame(raf);
    });
    const activeWords = $derived(wordMode && activeIndex >= 0 ? (wordLines[activeIndex]?.words ?? []) : []);
    const wordIndex = $derived(activeWords.length ? activeWord(activeWords, clockMs) : -1);
    const wordState = (j: number) => {
        const w = activeWords[j];
        if (j < wordIndex || (j === wordIndex && w.end_ms !== null && clockMs > w.end_ms)) return "lyric-word-sung";
        return j === wordIndex ? "lyric-word-now" : "lyric-word-todo";
    };

    // Traductions : celle de même horodatage (à une demi-seconde près)
    let translations = $state<{ lang: string; content: string }[]>([]);
    let lang = $state<string | null>(null);
    const translated = $derived(parseLrc(translations.find((tr) => tr.lang === lang)?.content));
    const translationOf = (time: number) => translated.find((tr) => Math.abs(tr.time - time) < 0.5)?.text ?? null;

    let scrollContainer = $state<HTMLDivElement | null>(null);
    const lineRefs: Record<number, HTMLElement> = {};
    let lastScrolledIndex = -1;

    // Monté hors écran puis glissé à la frame suivante ; démonté après la fermeture.
    let panelRendered = $state(false);
    let slideIn = $state(false);
    $effect(() => {
        let closeTimer: ReturnType<typeof setTimeout> | undefined;
        let rafId = 0;
        if ($lyricsPanelOpened) {
            panelRendered = true;
            rafId = requestAnimationFrame(() => (rafId = requestAnimationFrame(() => (slideIn = true))));
        } else {
            slideIn = false;
            closeTimer = setTimeout(() => (panelRendered = false), 450);
        }
        return () => {
            clearTimeout(closeTimer);
            cancelAnimationFrame(rafId);
        };
    });

    // Couleur de fond de repli, stable pour un même morceau
    const fallbackGradient = $derived.by(() => {
        if (!pathFile) return "from-emerald-900/40 via-violet-900/30 to-blue-900/40";
        const hash = Array.from(pathFile).reduce((acc, c) => acc + c.charCodeAt(0), 0);
        const palettes = [
            "from-emerald-700/40 via-teal-900/30 to-cyan-900/40",
            "from-violet-700/40 via-purple-900/30 to-fuchsia-900/40",
            "from-rose-700/40 via-pink-900/30 to-red-900/40",
            "from-amber-700/40 via-orange-900/30 to-red-900/40",
            "from-blue-700/40 via-indigo-900/30 to-purple-900/40",
            "from-emerald-700/40 via-green-900/30 to-lime-900/40",
        ];
        return palettes[hash % palettes.length];
    });

    // Panneau ouvert ou morceau changé : les paroles du morceau
    $effect(() => {
        if (!$lyricsPanelOpened) return;
        if (!pathFile) {
            status = "idle";
            lyrics = null;
            return;
        }
        fetchLyrics(pathFile);
    });

    async function fetchLyrics(path: string, refresh = false) {
        if (!refresh) status = "loading";
        error = null;
        lastScrolledIndex = -1;
        const { result, error: e } = refresh
            ? await sendJson<Lyrics | null>("/api/tags/lyrics/refresh", "POST", { path })
            : await sendJson<Lyrics | null>(`/api/tags/lyrics?path=${encodeURIComponent(path)}`);
        // Morceau changé entre-temps : ces paroles ne sont plus les bonnes
        if (path !== pathFile) return;
        if (e) {
            status = "error";
            error = e;
            return;
        }
        lyrics = result?.data ?? null;
        status = !lyrics || lyrics.source === "none" || (!lyrics.plain && !lyrics.synced) ? "empty" : "ready";
        void autosaveLyrics(path, lyrics?.source).then((saved) => saved && savedTo(path, saved, true));

        const found = await sendJson<{ lang: string; content: string }[]>(`/api/tags/lyrics/translations?path=${encodeURIComponent(path)}`);
        if (path !== pathFile) return;
        translations = found.result?.data ?? [];
        if (!translations.some((tr) => tr.lang === lang)) lang = null;
    }

    async function handleRefresh() {
        if (!pathFile || isRefreshing) return;
        isRefreshing = true;
        await fetchLyrics(pathFile, true);
        isRefreshing = false;
    }

    async function handleSave() {
        if (!pathFile || isSaving) return;
        isSaving = true;
        savedTo(pathFile, await saveLyrics(pathFile), false);
        isSaving = false;
    }

    // Texte brut dans le dossier de téléchargement ; page à imprimer après réglage.
    function handleDownload() {
        if (!lyrics || !track) return;
        downloadText(lyricsFileName(track.artist, track.title), lyricsText(lyrics) + "\n");
    }

    function handlePrint() {
        if (!lyrics || !track) return;
        const data = {
            text: lyricsText(lyrics),
            title: track.title,
            artist: track.artist,
            album: track.album,
            year: track.year,
            cover: coverUrl(track.thumbnail_path, "full"),
        };
        popinStore.open($t("lyrics.print_title"), LyricsPrintPopin, { data }, { size: "lg", icon: "lucide:printer" });
    }

    // Fichiers écrits : ce sont eux qui servent désormais. L'enregistrement d'office
    // reste discret, sauf en cas d'échec.
    let autosaveWarned = false;
    function savedTo(path: string, saved: LyricsSaved, quiet: boolean) {
        if (saved.error) {
            // Dossier en lecture seule… : prévenu une fois, pas à chaque morceau.
            if (quiet && autosaveWarned) return;
            autosaveWarned ||= quiet;
            toasts.push({ type: "error", title: $t("lyrics.save_failed"), message: saved.error });
            return;
        }
        if (saved.written.length && path === pathFile && lyrics) {
            // Ce sont désormais les fichiers écrits qui servent : le badge les nomme.
            const ecrit = (ext: string) => saved.written.some((n) => n.endsWith(`.${ext}`));
            const words_file = ecrit("lyricsfile.yaml") ? "lyricsfile.yaml" : undefined;
            const lines_file = ecrit("lrc") ? "lrc" : words_file ?? lyrics.lines_file;
            lyrics = { ...lyrics, source: "sidecar", lines_file, words_file };
        }
        if (quiet) return;
        toasts.push(saved.written.length
            ? { type: "success", title: $t("lyrics.saved"), message: saved.written.join(", ") }
            : { type: "info", title: $t("lyrics.saved_already"), message: $t("lyrics.saved_already_desc") });
    }

    // La ligne chantée reste au centre ; un saut (plus de 3 lignes) sans animation
    $effect(() => {
        const idx = activeIndex;
        if (status !== "ready" || idx < 0 || !scrollContainer) return;
        const el = lineRefs[idx];
        const isSeek = Math.abs(idx - lastScrolledIndex) > 3 || lastScrolledIndex === -1;
        lastScrolledIndex = idx;
        el?.scrollIntoView({ behavior: isSeek ? "instant" : "smooth", block: "center" });
    });
</script>

<button
    type="button"
    aria-label={$t("lyrics.close")}
    tabindex="-1"
    class="fixed inset-0 z-40 bg-black/30 dark:bg-black/50 backdrop-blur-md transition-all duration-400 ease-[cubic-bezier(0.16,1,0.3,1)]
           {$lyricsPanelOpened ? 'opacity-100 pointer-events-auto' : 'opacity-0 pointer-events-none'}"
    onclick={closeLyricsPanel}
></button>

<aside
    class="shell-panneau fixed right-0 top-0 z-50 h-dvh w-full sm:w-lg lg:w-xl 2xl:w-2xl overflow-hidden flex-col
           shadow-[-12px_0_60px_rgba(0,0,0,0.5)] transform transition-transform duration-400 ease-[cubic-bezier(0.16,1,0.3,1)]
           {slideIn ? 'translate-x-0' : 'translate-x-full'} {panelRendered ? 'flex' : 'hidden'}"
    aria-hidden={!$lyricsPanelOpened}
    aria-label={$t("player.lyrics")}
    style="font-family: 'Figtree Variable', 'Inter Variable', system-ui, sans-serif;"
>
    <!-- Fond : pochette floutée par le serveur, sinon un dégradé -->
    <div class="absolute inset-0 -z-10 overflow-hidden bg-neutral-900">
        {#if track?.thumbnail_path}
            <CoverImg path={track.thumbnail_path} size="blur" class="absolute -inset-10 w-[calc(100%+80px)] h-[calc(100%+80px)] scale-110 opacity-90 saturate-150" />
        {:else}
            <div class="absolute inset-0 bg-linear-to-br {fallbackGradient}"></div>
            <div class="absolute -top-20 -left-20 w-96 h-96 rounded-full bg-white/10 blur-3xl"></div>
            <div class="absolute -bottom-20 -right-20 w-96 h-96 rounded-full bg-black/30 blur-3xl"></div>
        {/if}
    </div>
    <div class="absolute inset-0 bg-black/55 backdrop-blur-xl pointer-events-none"></div>
    <div class="absolute inset-0 bg-linear-to-b from-black/30 via-transparent to-black/40 pointer-events-none"></div>

    <div class="relative z-20 flex items-center justify-between px-6 py-4 border-b border-white/8">
        <div class="flex items-center gap-3 min-w-0">
            <div class="w-9 h-9 rounded-lg bg-white/10 backdrop-blur-md flex items-center justify-center shrink-0">
                <Icon icon="lucide:mic-vocal" width={17} class="text-white" />
            </div>
            <div class="min-w-0">
                <div class="text-sm font-semibold text-white">{$t("player.lyrics")}</div>
                {#if status === "ready" && lyrics}
                    <div class="flex items-center gap-1.5 text-[10px] text-white/60 mt-0.5">
                        {#if wordMode}
                            <span class="px-1.5 py-px rounded bg-accent-500/20 text-accent-300 font-medium">{$t("lyrics.word_synced")}</span>
                        {:else if lines.length > 0}
                            <span class="px-1.5 py-px rounded bg-emerald-500/20 text-emerald-300 font-medium">{$t("lyrics.synced")}</span>
                        {/if}
                        <span>{fichierLu ? $t("mini.src_file").replace("{ext}", `.${fichierLu}`) : LYRICS_SOURCES[lyrics.source] ? $t(LYRICS_SOURCES[lyrics.source]) : lyrics.source}</span>
                    </div>
                {/if}
            </div>
        </div>

        <div class="flex items-center gap-1 shrink-0">
            {#if translations.length}
                <select bind:value={lang} aria-label={$t("ui.traduction")}
                        class="h-8 py-0 pl-2 pr-7 text-xs rounded-md border-white/15 bg-white/10 text-white focus:ring-emerald-400/40">
                    <option value={null}>{$t("ui.original")}</option>
                    {#each translations as tr (tr.lang)}<option value={tr.lang}>{tr.lang.toUpperCase()}</option>{/each}
                </select>
            {/if}
            {#if status === "ready" && wordLines.length > 0}
                <!-- Mot à mot ↔ ligne à ligne -->
                <button
                    type="button"
                    class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer transition-colors hover:bg-white/10
                           {wordMode ? 'text-accent-300' : 'text-white/60 hover:text-white'}"
                    onclick={() => settingsStore.toggle("lyrics_word_sync")}
                    aria-pressed={wordMode}
                    aria-label={wordMode ? $t("lyrics.show_lines") : $t("lyrics.show_words")}
                    title={wordMode ? $t("lyrics.show_lines") : $t("lyrics.show_words")}
                >
                    <Icon icon="lucide:whole-word" width={16} />
                </button>
            {/if}
            {#if status === "ready" && lyrics?.source === "lrclib"}
                <button
                    type="button"
                    class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-white hover:bg-white/10 transition-colors"
                    onclick={handleSave}
                    disabled={isSaving}
                    aria-label={$t("lyrics.save")}
                    title={$t("lyrics.save_hint")}
                >
                    <Icon icon={isSaving ? "lucide:loader-2" : "lucide:save"} width={14} class={isSaving ? "animate-spin" : ""} />
                </button>
            {/if}
            {#if status === "ready"}
                <button
                    type="button"
                    class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-white hover:bg-white/10 transition-colors"
                    onclick={handleDownload}
                    aria-label={$t("lyrics.download")}
                    title={$t("lyrics.download_hint")}
                >
                    <Icon icon="lucide:download" width={14} />
                </button>
                <button
                    type="button"
                    class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-white hover:bg-white/10 transition-colors"
                    onclick={handlePrint}
                    aria-label={$t("lyrics.print")}
                    title={$t("lyrics.print_hint")}
                >
                    <Icon icon="lucide:printer" width={14} />
                </button>
            {/if}
            {#if status === "ready" || status === "empty"}
                <button
                    type="button"
                    class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-white hover:bg-white/10 transition-colors"
                    onclick={handleRefresh}
                    disabled={isRefreshing}
                    aria-label={$t("lyrics.search_again")}
                    title={$t("lyrics.search_again")}
                >
                    <Icon icon="lucide:refresh-cw" width={14} class={isRefreshing ? "animate-spin" : ""} />
                </button>
            {/if}
            <button type="button" class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-white hover:bg-white/10 transition-colors"
                    onclick={closeLyricsPanel} aria-label={$t("common.close")}>
                <Icon icon="lucide:x" width={16} />
            </button>
        </div>
    </div>

    {#if track || $player.media}
        <div class="relative z-10 px-6 pt-4 pb-2">
            <NowPlayingCard variant="blur" />
        </div>
    {/if}

    <div class="relative z-10 flex-1 overflow-y-auto scrollbar-app px-6" bind:this={scrollContainer}>
        {#if !pathFile || status === "idle"}
            <div class="flex flex-col items-center justify-center h-full text-center">
                <Icon icon="lucide:music" width={36} class="text-white/30 mb-3" />
                <p class="text-sm text-white/60">{$t("lyrics.no_track")}</p>
            </div>
        {:else if status === "loading"}
            <div class="flex flex-col items-center justify-center h-full text-center">
                <div class="relative mb-4">
                    <div class="w-12 h-12 rounded-full bg-white/10 backdrop-blur-md flex items-center justify-center">
                        <Icon icon="lucide:loader-2" width={20} class="animate-spin text-white" />
                    </div>
                    <div class="absolute inset-0 rounded-full bg-emerald-500/30 blur-xl animate-pulse motion-reduce:animate-none"></div>
                </div>
                <p class="text-sm text-white/80 font-medium mb-1">{$t("lyrics.searching")}</p>
                <p class="text-xs text-white/40">{$t("lyrics.searching_desc")}</p>
            </div>
        {:else if status === "error"}
            <div class="flex flex-col items-center justify-center h-full text-center px-4">
                <div class="w-12 h-12 rounded-full bg-red-500/20 flex items-center justify-center mb-3">
                    <Icon icon="lucide:wifi-off" width={20} class="text-red-300" />
                </div>
                <p class="text-sm font-medium text-white mb-1">{$t("lyrics.offline")}</p>
                <p class="text-xs text-white/50 mb-5">{error}</p>
                <button type="button" class="text-xs px-4 py-2 rounded-full cursor-pointer bg-white/15 backdrop-blur-md text-white hover:bg-white/25 border border-white/15 transition-colors"
                        onclick={() => pathFile && fetchLyrics(pathFile)}>
                    {$t("common.retry")}
                </button>
            </div>
        {:else if status === "empty"}
            <div class="flex flex-col items-center justify-center h-full text-center px-4">
                <div class="w-12 h-12 rounded-full bg-white/10 flex items-center justify-center mb-3">
                    <Icon icon="lucide:file-x" width={20} class="text-white/60" />
                </div>
                <p class="text-sm font-medium text-white mb-1">{$t("lyrics.empty")}</p>
                <p class="text-xs text-white/50 mb-5 max-w-65">{$t("lyrics.empty_desc")}</p>
                <button type="button" class="text-xs px-4 py-2 rounded-full cursor-pointer bg-white/15 backdrop-blur-md text-white hover:bg-white/25 border border-white/15 transition-colors"
                        onclick={handleRefresh}>
                    {$t("lyrics.search_again")}
                </button>
            </div>
        {:else if lines.length > 0}
            <!-- Karaoké synchronisé -->
            <div class="flex flex-col gap-1">
                <div class="h-12"></div>
                {#each lines as line, i (i)}
                    {@const traduction = lang ? translationOf(line.time) : null}
                    <button
                        type="button"
                        bind:this={lineRefs[i]}
                        onclick={() => player.seek(line.time)}
                        class="lyric-line block w-full text-left cursor-pointer px-2 py-3 rounded-lg text-5xl leading-[1.1] font-black tracking-tight
                               transition-all duration-700 ease-out hover:bg-white/5
                               {i === activeIndex ? 'lyric-active' : i < activeIndex ? 'lyric-past' : 'lyric-future'}"
                    >
                        {#if i === activeIndex && activeWords.length}
                            <!-- Mot à mot : le mot chanté prend la couleur d'accent -->
                            <span class="sr-only">{line.text}</span><span aria-hidden="true">{#each activeWords as w, j (j)}<span class="lyric-word {wordState(j)}">{w.text}</span>{/each}</span>
                        {:else}
                            {line.text || "♪"}
                        {/if}
                        {#if traduction}<span class="block mt-1 text-xl font-semibold italic tracking-normal opacity-75">{traduction}</span>{/if}
                    </button>
                {/each}
                <div class="h-[55vh]"></div>
            </div>
        {:else if lyrics?.plain}
            <div class="text-xl leading-relaxed font-semibold text-white/85 whitespace-pre-line py-12 tracking-tight">{lyrics.plain}</div>
        {/if}
    </div>
</aside>
