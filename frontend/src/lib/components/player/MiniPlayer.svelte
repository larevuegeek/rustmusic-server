<script lang="ts">
    // Mini-lecteur (repris de la 0.4) : carte compacte teintée par la pochette, file et
    // paroles en onglets repliables. `fenetre` : il occupe toute sa fenêtre (incrustation,
    // ou page /mini de l'application installée) ; sinon, une carte au milieu de l'onglet.
    import Icon from "@iconify/svelte";
    import { tick } from "svelte";
    import { fade } from "svelte/transition";

    import { lang, t, tc } from "#lib/i18n/i18n.ts";
    import { sendJson } from "#lib/api/json.ts";
    import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
    import LoadingRing from "#lib/components/ui/loader/LoadingRing.svelte";
    import LogoRustMusic from "#lib/components/ui/logo/LogoRustMusic.svelte";
    import RadioLogo from "#lib/components/radio/RadioLogo.svelte";
    import MicroPlayer from "./MicroPlayer.svelte";
    import MiniVolume from "./MiniVolume.svelte";
    import PlayerProgressBar from "./PlayerProgressBar.svelte";
    import { lossyBitrate, player, playerTime } from "#lib/stores/player/player.store.ts";
    import { lyricsPosition, seekLyrics } from "#lib/stores/player/lyricsOffset.store.ts";
    import { liked } from "#lib/stores/playlist/like.store.ts";
    import { couleurMorceau } from "#lib/stores/player/trackColor.store.ts";
    import { enterMicroPlayer, exitMiniPlayer, microPlayerActive, reportCollapsedHeight, setMiniExpanded } from "#lib/stores/ui/miniPlayer.store.ts";
    import { settingsStore } from "#lib/stores/settings/settings.store.ts";
    import { queuePastOpen, toggleQueuePast } from "#lib/stores/ui/queuePast.store.ts";
    import type { TrackListRow } from "#lib/types/response/library.ts";
    import type { Lyrics } from "#lib/types/response/tags.ts";
    import { autosaveLyrics, shownLyrics } from "#lib/api/lyrics.ts";
    import { CHAINE, dsdLabel, isDsd, minutesSeconds, pipelineMode } from "#lib/utils/audioChain.ts";
    import { activeLine, LYRICS_SOURCES, lyricsFileShown, parseLrc } from "#lib/utils/lrc.ts";
    import { FollowCurrent } from "#lib/utils/followCurrent.svelte.ts";
    import { keyTaken } from "#lib/utils/keyboard.ts";
    import { QueueDrag } from "#lib/utils/queueDrag.svelte.ts";
    import { motion } from "#lib/utils/motion.ts";

    let {
        fenetre = false,
        onrestore = exitMiniPlayer,
        onclose = null,
    }: {
        fenetre?: boolean;
        /** « Revenir au lecteur complet ». */
        onrestore?: () => void;
        /** Fermer : par défaut, la lecture s'arrête et l'application revient. */
        onclose?: (() => void) | null;
    } = $props();

    const media = $derived($player.media);
    const radio = $derived(media?.kind === "radio" ? media : null);
    const track = $derived(media ? null : ($player.queue[$player.index] ?? null));
    const aime = $derived(!!track && $liked.paths.has(track.path));
    const hasTrack = $derived(!!track || (!!media && !radio));
    const isPlaying = $derived($player.playing);
    const enAttente = $derived(isPlaying && $player.buffering);
    const duration = $derived($playerTime.duration);
    const position = $derived($playerTime.position);
    const percent = $derived(duration ? Math.min(100, Math.max(0, (position / duration) * 100)) : 0);

    // « FLAC » + « 16/44,1 » ; le DSD n'a qu'une fréquence.
    const dsd = $derived(isDsd(track?.audio_format));
    const format = $derived(!track ? null : dsd ? dsdLabel(track.sample_rate) : ((track.audio_format ?? track.extension)?.toUpperCase() ?? null));
    const qualite = $derived.by(() => {
        const sr = track?.sample_rate;
        if (!sr || dsd) return "";
        const khz = new Intl.NumberFormat($lang, { maximumFractionDigits: 1 }).format(sr / 1000);
        return track?.bits_per_sample ? `${track.bits_per_sample}/${khz}` : `${khz} kHz`;
    });
    const chaine = $derived.by(() => {
        const m = pipelineMode(track, $settingsStore.stream_quality && track ? lossyBitrate() : 0);
        return m ? CHAINE[m] : null;
    });

    // ─── Onglets : recliquer l'onglet ouvert le replie ───
    type Onglet = "queue" | "lyrics" | null;
    let onglet = $state<Onglet>(null);
    function toggleTab(o: Exclude<Onglet, null>) {
        onglet = onglet === o ? null : o;
        setMiniExpanded(onglet !== null);
    }

    // ─── File : le titre en cours en tête, puis la suite ───
    const currentIndex = $derived($player.index);
    const enCours = $derived(currentIndex > -1 ? ($player.queue[currentIndex] ?? null) : null);
    const suite = $derived(currentIndex > -1 ? $player.queue.slice(currentIndex + 1) : $player.queue);
    const aVenir = $derived(suite.length + (enCours ? 1 : 0));
    const absoluteIndex = (i: number) => (currentIndex > -1 ? currentIndex + 1 : 0) + i;

    // Titres précédents (#111) : trois restent visibles au-dessus de celui en cours.
    const precedents = $derived(enCours && !media ? $player.queue.slice(0, currentIndex) : []);
    const deplie = $derived($queuePastOpen && precedents.length > 0);
    const suivi = new FollowCurrent(() => 3 * 52 + 4);
    let dejaDeplie: boolean | null = null;
    $effect(() => {
        void currentIndex;
        const ouvert = deplie && onglet === "queue";
        if (ouvert) suivi.place(dejaDeplie === true, dejaDeplie !== true);
        else if (dejaDeplie) suivi.reset();
        dejaDeplie = ouvert;
    });
    function lireRang(index: number) {
        player.jump(index);
        if (deplie) void tick().then(() => suivi.place(true, true));
    }

    // Glisser-déposer par la poignée (elle capture le pointeur), comme dans la file complète.
    const dragging = new QueueDrag((from, to) => player.move(from, to), () => absoluteIndex(0));

    /** Entrée lit le titre ; Alt + ↑ ou ↓ le déplace d'un rang, le focus le suit. */
    function onRowKey(e: KeyboardEvent, rang: number) {
        const row = e.currentTarget as HTMLElement;
        if (e.target !== row) return;
        if (e.key === "Enter") return lireRang(rang);
        const to = rang + (e.key === "ArrowUp" ? -1 : 1);
        if (!e.altKey || !["ArrowUp", "ArrowDown"].includes(e.key)) return;
        e.preventDefault();
        e.stopPropagation();
        if (to < absoluteIndex(0) || to >= $player.queue.length) return;
        player.move(rang, to);
        void tick().then(() => row.parentElement?.querySelector<HTMLElement>(`[data-qi="${to}"]`)?.focus());
    }

    // Une file de milliers de titres : un lot à la fois, comme la file complète.
    const LOT = 150;
    let affiches = $state(LOT);
    let affichesAvant = $state(LOT);
    const premier = $derived(Math.max(0, precedents.length - affichesAvant));

    // ─── Paroles synchronisées ───
    let lyrics = $state<Lyrics | null>(null);
    let etat = $state<"idle" | "loading" | "ready" | "empty" | "error">("idle");
    let parolesDe = "";
    let boite = $state<HTMLDivElement | null>(null);
    const elLignes: Record<number, HTMLElement> = {};
    const lignes = $derived(parseLrc(lyrics?.synced));
    const active = $derived(lignes.length > 0 ? activeLine(lignes, $lyricsPosition) : -1);

    async function loadLyrics(path: string) {
        etat = "loading";
        lyrics = null;
        parolesDe = path;
        const { result } = await sendJson<Lyrics | null>(`/api/tags/lyrics?path=${encodeURIComponent(path)}`);
        if (parolesDe !== path) return;
        if (!result?.valid) {
            etat = "error";
            return;
        }
        lyrics = shownLyrics(result?.data ?? null);
        etat = lyrics && (lyrics.synced || lyrics.plain) ? "ready" : "empty";
        void autosaveLyrics(path, lyrics);
    }

    $effect(() => {
        const path = track?.path;
        if (onglet === "lyrics" && path && path !== parolesDe) loadLyrics(path);
    });

    // La ligne courante au milieu ; sans animation à l'ouverture.
    let dejaCentre = false;
    $effect(() => {
        const i = active;
        if (onglet !== "lyrics" || i < 0 || !boite) {
            dejaCentre = false;
            return;
        }
        const el = elLignes[i];
        if (!el) return;
        const haut = el.offsetTop - boite.clientHeight / 2 + el.offsetHeight / 2;
        boite.scrollTo({ top: haut, behavior: dejaCentre && motion(1) ? "smooth" : "instant" });
        dejaCentre = true;
    });

    // ─── Fenêtre : la partie repliée, mesurée ; la fenêtre d'incrustation s'y ajuste ───
    let entete = $state<HTMLDivElement | null>(null);
    // Présent dans les deux formes (mini et micro) : c'est lui qui dit dans quelle fenêtre on est
    let racine = $state<HTMLDivElement | null>(null);
    $effect(() => {
        const el = entete;
        if (!el || !fenetre) return;
        reportCollapsedHeight(el.offsetHeight);
        const ro = new ResizeObserver(() => reportCollapsedHeight(el.offsetHeight));
        ro.observe(el);
        return () => ro.disconnect();
    });

    function fermer() {
        if (onclose) return onclose();
        if ($player.playing) player.toggle();
        exitMiniPlayer();
    }

    // Espace : lecture / pause, dans la fenêtre du mini-lecteur aussi
    $effect(() => {
        const doc = racine?.ownerDocument;
        if (!doc || doc === document) return;
        const onKey = (e: KeyboardEvent) => {
            if (e.code === "Space" && !keyTaken(e)) {
                e.preventDefault();
                player.toggle();
            }
        };
        doc.addEventListener("keydown", onKey);
        return () => doc.removeEventListener("keydown", onKey);
    });

    const SANS_POCHETTE = "/images/no-cd.png";

    const tb = "w-7 h-7 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--lc-ic) hover:bg-(--lc-survol) hover:text-(--lc-tx)";
    const ib = "w-9 h-9 flex items-center justify-center rounded-full cursor-pointer transition-colors text-(--lc-ic-fort) hover:bg-(--lc-survol)";
    const entetePanneau = "flex items-center justify-between px-4 pt-3 pb-1.5 text-[10px] font-bold uppercase tracking-[0.12em] text-(--lc-mu)";
</script>

{#snippet titres(item: TrackListRow, actif = false)}
    <span class="w-10 h-10 shrink-0 rounded-md overflow-hidden bg-(--lc-survol)">
        <CoverImg path={item.thumbnail_path} alt="" class="w-full h-full" />
    </span>
    <span class="min-w-0 flex-1">
        <span class="block truncate text-sm font-semibold {actif ? 'text-(--lc-acc)' : 'text-(--lc-tx)'}">{item.title}</span>
        <span class="block truncate text-xs text-(--lc-mu)">{item.artist ?? ""}</span>
    </span>
{/snippet}

<!-- Durée ; au survol (ou au clavier), le bouton qui retire le titre prend sa place. -->
{#snippet finDeRang(item: TrackListRow, index: number)}
    <span class="relative shrink-0 flex items-center justify-end min-w-6.5 h-6.5">
        {#if item.duration}
            <span class="font-mono text-[11px] tabular-nums text-(--lc-mu) group-hover:invisible group-has-[:focus-visible]:invisible">{minutesSeconds(item.duration)}</span>
        {/if}
        <button type="button" class="absolute right-0 top-0 flex w-6.5 h-6.5 items-center justify-center rounded-md cursor-pointer text-(--lc-mu) hover:bg-(--lc-survol) hover:text-(--lc-tx)
                                     opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                title={$t("mini.remove")} aria-label={$t("mini.remove")} onclick={(e) => { e.stopPropagation(); player.remove(index); }}>
            <Icon icon="material-symbols-light:close-rounded" width="16" />
        </button>
    </span>
{/snippet}

<!-- Longue file : la suite à la demande. -->
{#snippet lot(reste: number, montrer: () => void)}
    <button type="button" class="mx-1.5 w-[calc(100%-0.75rem)] rounded-[10px] py-2 text-xs font-semibold cursor-pointer text-(--lc-mu) hover:text-(--lc-tx) hover:bg-(--lc-survol) transition-colors" onclick={montrer}>
        {$t("server.show_more").replace("{n}", Math.min(LOT, reste).toLocaleString($lang))}
    </button>
{/snippet}

<div class="contents" bind:this={racine}>
{#if $microPlayerActive}
    <MicroPlayer {fenetre} onclose={fermer} />
{:else}
    <div
        class="lecteur mini-lecteur flex flex-col overflow-hidden select-none
               {fenetre ? 'fixed inset-0' : 'fixed inset-x-0 top-1/2 -translate-y-1/2 mx-auto w-95 max-w-[calc(100vw-2rem)] max-h-[90vh] rounded-[18px] shadow-[0_30px_80px_rgba(0,0,0,0.35)]!'}"
        style:--lh={$couleurMorceau.h}
        style:--ls={$couleurMorceau.s}
    >
        <!-- Partie repliée, mesurée : la fenêtre s'y ajuste au pixel. -->
        <div bind:this={entete} class="shrink-0">
            <div class="h-8.5 flex items-center gap-0.5 pl-3 pr-1.5">
                <div class="flex-1 h-full flex items-center gap-1">
                    <span class="flex pointer-events-none"><LogoRustMusic width={104} /></span>
                </div>
                <button type="button" class={tb} title={$t("mini.micro")} aria-label={$t("mini.micro")} onclick={() => enterMicroPlayer()}>
                    <Icon icon="ph:picture-in-picture" width="17" />
                </button>
                <button type="button" class={tb} title={$t("mini.restore")} aria-label={$t("mini.restore")} onclick={() => onrestore()}>
                    <Icon icon="material-symbols-light:open-in-full-rounded" width="17" />
                </button>
                <button type="button" class="{tb} hover:bg-[#c42b1c]! hover:text-white!" title={$t("common.close")} aria-label={$t("common.close")} onclick={fermer}>
                    <Icon icon="material-symbols-light:close-rounded" width="18" />
                </button>
            </div>

            <!-- Pochette, titre, qualité · j'aime -->
            <div class="flex items-center gap-3.5 px-4 pt-1">
                {#if radio}
                    <RadioLogo src={radio.image} path={radio.logoPath} icone={30} class="lecteur-pochette w-21 h-21 shrink-0 rounded-[10px]" />
                {:else}
                    <div class="lecteur-pochette w-21 h-21 shrink-0 rounded-[10px] overflow-hidden">
                        {#if track}
                            <CoverImg path={track.thumbnail_path} alt="" class="w-full h-full" />
                        {:else}
                            <img src={media?.image ?? SANS_POCHETTE} alt="" class="w-full h-full object-cover" />
                        {/if}
                    </div>
                {/if}
                <div class="min-w-0 flex-1 flex flex-col gap-0.75">
                    {#if media}
                        <span class="truncate text-lg font-extrabold tracking-[-0.01em] text-(--lc-tx)" title={media.title}>{media.title}</span>
                        {#if media.subtitle}<span class="truncate text-sm font-medium text-(--lc-acc)">{media.subtitle}</span>{/if}
                    {:else}
                        <span class="truncate text-lg font-extrabold tracking-[-0.01em] text-(--lc-tx)" title={track?.title}>{track?.title ?? $t("player.no_track")}</span>
                        {#if track?.artist}<span class="truncate text-sm font-medium text-(--lc-acc)">{track.artist}</span>{/if}
                    {/if}
                    {#if track && (format || qualite)}
                        <div class="mt-1.25 flex items-center gap-2 min-w-0 font-mono text-[10px] text-(--lc-tx2)">
                            {#if format}<span class="px-1.75 py-0.5 rounded-[5px] font-medium tracking-[0.05em] bg-(--lc-fmt-bg) text-(--lc-fmt-tx)">{format}</span>{/if}
                            {#if qualite}<span class="whitespace-nowrap">{qualite}</span>{/if}
                            {#if chaine}
                                <span class="flex items-center gap-1.25 min-w-0 whitespace-nowrap"><span class="w-1.25 h-1.25 shrink-0 rounded-full {chaine.point}"></span><span class="truncate">{$t(chaine.cle)}</span></span>
                            {/if}
                        </div>
                    {/if}
                </div>
                {#if track}
                    <button type="button" class="favori self-start w-8 h-8 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors hover:bg-(--lc-survol)
                                                {aime ? 'text-(--lc-acc)' : 'text-(--lc-ic) hover:text-(--lc-tx)'}"
                            title={$t("player.like")} aria-label={$t("player.like")} aria-pressed={aime} onclick={() => liked.toggle(track.path)}>
                        <Icon icon={aime ? "material-symbols:favorite-rounded" : "material-symbols-light:favorite-outline-rounded"} width="20" />
                    </button>
                {/if}
            </div>

            <!-- Commandes et progression -->
            <div class="flex items-center gap-3 px-4 pt-3">
                <div class="flex items-center gap-0.5 shrink-0">
                    <button type="button" class={ib} title={$t("player.prev")} aria-label={$t("player.prev")} onclick={() => player.previous()}>
                        <Icon icon="material-symbols:skip-previous-rounded" width="28" />
                    </button>
                    <button type="button" class="lecteur-lecture relative w-11.5 h-11.5 flex items-center justify-center rounded-full cursor-pointer transition-transform hover:scale-105 active:scale-95 bg-(--lc-play) text-(--lc-play-tx)"
                            title={enAttente ? $t("player.preparing") : isPlaying ? $t("player.pause") : $t("player.play")} aria-label={isPlaying ? $t("player.pause") : $t("player.play")}
                            aria-busy={enAttente} onclick={() => player.toggle()}>
                        <Icon icon={isPlaying ? "material-symbols:pause-rounded" : "material-symbols:play-arrow-rounded"} width="28" />
                        <LoadingRing actif={enAttente} />
                    </button>
                    <button type="button" class={ib} title={$t("player.next")} aria-label={$t("player.next")} onclick={() => player.next()}>
                        <Icon icon="material-symbols:skip-next-rounded" width="28" />
                    </button>
                </div>
                {#if radio}
                    <!-- Radio : le direct, ou le retard et le retour au direct. -->
                    <div class="flex-1 min-w-0 flex items-center justify-center gap-2 text-[10.5px]">
                        {#if $player.liveDelay >= 3}
                            <button type="button" onclick={() => player.goLive()}
                                    class="h-6 px-2.5 inline-flex items-center gap-1 rounded-full cursor-pointer font-bold bg-rose-600 text-white hover:bg-rose-500">
                                <Icon icon="material-symbols:fast-forward-rounded" width="14" />{$t("radios.go_live")}
                            </button>
                        {:else}
                            <span class="inline-flex items-center gap-1.5 font-bold uppercase tracking-wider text-rose-600 dark:text-rose-300">
                                <span class="w-1.5 h-1.5 rounded-full bg-current {isPlaying ? 'animate-pulse motion-reduce:animate-none' : ''}"></span>{$t("radios.live")}
                            </span>
                        {/if}
                    </div>
                {:else}
                    <div class="flex-1 min-w-0 flex flex-col gap-0.5">
                        <PlayerProgressBar position={percent} disabled={!duration} onseek={(p) => duration && player.seek((p / 100) * duration)} />
                        <div class="flex justify-between font-mono text-[10px] tabular-nums text-(--lc-mu)">
                            <span>{minutesSeconds(position)}</span><span>{minutesSeconds(duration)}</span>
                        </div>
                    </div>
                {/if}
                <MiniVolume buttonClass={ib} />
            </div>

            <!-- Onglets File / Paroles -->
            <div class="grid grid-cols-2 gap-1 mx-3 mt-3.5 mb-3 p-0.75 rounded-[11px] border bg-(--lc-seg) border-(--lc-seg-bd)" role="tablist">
                {#each [{ id: "queue", icone: "material-symbols-light:queue-music-rounded", libelle: $t("mini.queue_tab") }, { id: "lyrics", icone: "material-symbols-light:lyrics-outline-rounded", libelle: $t("mini.lyrics") }] as o (o.id)}
                    {@const ouvert = onglet === o.id}
                    <button type="button" role="tab" aria-selected={ouvert}
                            class="h-8 flex items-center justify-center gap-1.75 rounded-lg text-[13px] font-semibold cursor-pointer transition-colors
                                   {ouvert ? 'bg-(--lc-seg-on) text-(--lc-tx) shadow-[0_1px_2px_rgba(0,0,0,0.08),inset_0_1px_0_rgba(255,255,255,0.06)]' : 'text-(--lc-tx2) hover:text-(--lc-tx)'}"
                            onclick={() => toggleTab(o.id as "queue" | "lyrics")}>
                        <Icon icon={o.icone} width="18" class={ouvert ? "text-(--lc-acc)" : ""} />
                        {o.libelle}
                        {#if o.id === "queue" && aVenir > 0}
                            <span class="px-1.5 py-px rounded-lg font-mono text-[10px] bg-(--lc-survol) text-(--lc-tx2)">{aVenir}</span>
                        {/if}
                    </button>
                {/each}
            </div>
        </div>

        <!-- Panneau déroulé -->
        {#if onglet}
            <div class="relative flex-1 min-h-0 {fenetre ? '' : 'h-75'} flex flex-col border-t border-(--lc-trait) bg-(--lc-panneau)" in:fade={{ duration: motion(160), delay: motion(60) }}>
                {#if onglet === "queue"}
                    {#if precedents.length > 0}
                        <button type="button" aria-expanded={$queuePastOpen} onclick={toggleQueuePast}
                                class="shrink-0 w-full h-9.5 px-4 flex items-center justify-between cursor-pointer border-b border-(--lc-trait) text-(--lc-mu) hover:bg-(--lc-survol) transition-colors">
                            <span class="text-[10px] font-bold uppercase tracking-[0.12em]">{$tc(precedents.length, "mini.past_one", "mini.past_count", { n: precedents.length.toLocaleString($lang) })}</span>
                            <Icon icon="lucide:chevron-down" width="14" class="transition-transform duration-200 {$queuePastOpen ? 'rotate-180' : ''}" />
                        </button>
                    {/if}
                    <div bind:this={suivi.box} onscroll={suivi.scrolled} class="relative flex-1 min-h-0 overflow-y-auto scrollbar-app pb-2">
                        {#if deplie}
                            <div class="pt-1">
                                {#if premier > 0}
                                    {@render lot(premier, () => (affichesAvant += LOT))}
                                {/if}
                                {#each precedents.slice(premier) as item, j (premier + j + ":" + item.id)}
                                    {@const i = premier + j}
                                    <div class="group relative flex items-center gap-3 mx-1.5 py-1.5 pl-2 pr-2.5 rounded-[10px] opacity-60 hover:opacity-100 focus-within:opacity-100 transition-[background-color,opacity] hover:bg-(--lc-survol)">
                                        <button type="button" class="absolute inset-0 rounded-[10px] cursor-pointer" aria-label={item.title} onclick={() => lireRang(i)}></button>
                                        <span class="w-3.5 shrink-0"></span>
                                        {@render titres(item)}
                                        {@render finDeRang(item, i)}
                                    </div>
                                {/each}
                            </div>
                        {/if}
                        {#if enCours}
                            <p bind:this={suivi.card} class={entetePanneau}>{$t("mini.now_playing")}</p>
                            <div class="flex items-center gap-3 mx-1.5 py-1.5 pl-2 pr-2.5 rounded-[10px] bg-(--lc-encours)">
                                <span class="w-3.5 shrink-0"></span>
                                {@render titres(enCours, true)}
                                <span class="mini-eq flex items-end gap-0.5 h-3 shrink-0" data-pause={isPlaying && !media ? undefined : ""}><i></i><i></i><i></i></span>
                            </div>
                        {/if}

                        <div class={entetePanneau}>
                            <span>{$tc(suite.length, "mini.next_one", "mini.next_count", { n: String(suite.length) })}</span>
                            {#if suite.length > 0 && enCours}
                                <button type="button" class="normal-case tracking-normal text-[11px] font-semibold cursor-pointer text-(--lc-mu) hover:text-(--lc-tx)"
                                        title={$t("mini.clear_next_hint")} onclick={() => player.clearUpcoming()}>{$t("mini.clear_next")}</button>
                            {/if}
                        </div>

                        {#if suite.length === 0}
                            <p class="px-4 py-4 text-xs text-(--lc-mu)">{$t("mini.queue_empty")}</p>
                        {:else}
                            {#each suite.slice(0, affiches) as item, i (absoluteIndex(i) + ":" + item.id)}
                                {@const rang = absoluteIndex(i)}
                                {@const mark = dragging.mark(rang)}
                                <div
                                    data-qi={rang}
                                    role="button"
                                    tabindex="0"
                                    class="group flex items-center gap-3 mx-1.5 py-1.5 pl-2 pr-2.5 rounded-[10px] cursor-pointer transition-colors hover:bg-(--lc-survol)
                                           {dragging.from === rang ? 'opacity-50' : ''} {mark === 'above' ? 'shadow-[inset_0_2px_0_var(--lc-acc)]' : mark === 'below' ? 'shadow-[inset_0_-2px_0_var(--lc-acc)]' : ''}"
                                    onclick={() => lireRang(rang)}
                                    onkeydown={(e) => onRowKey(e, rang)}
                                >
                                    <span class="w-3.5 shrink-0 flex justify-center text-(--lc-mu2) opacity-0 group-hover:opacity-100 pointer-coarse:opacity-100 cursor-grab active:cursor-grabbing touch-none"
                                          title={`${$t("mini.move")} (Alt + ↑ ↓)`} role="presentation" onpointerdown={(e) => dragging.grab(e, rang)} onpointermove={dragging.drag} onpointerup={dragging.drop} onpointercancel={dragging.cancel}
                                          onclick={(e) => e.stopPropagation()}>
                                        <Icon icon="material-symbols-light:drag-indicator" width="16" />
                                    </span>
                                    {@render titres(item)}
                                    {@render finDeRang(item, rang)}
                                </div>
                            {/each}
                            {#if suite.length > affiches}
                                {@render lot(suite.length - affiches, () => (affiches += LOT))}
                            {/if}
                        {/if}
                    </div>
                {:else}
                    <div bind:this={boite} class="mini-paroles relative flex-1 min-h-0 overflow-y-auto scrollbar-app">
                        {#if !track}
                            <p class="py-24 text-center text-xs text-(--lc-mu)">{$t("lyrics.no_track")}</p>
                        {:else if etat === "error"}
                            <div class="py-20 px-5 flex flex-col items-center gap-2 text-center text-xs text-(--lc-mu)">
                                {$t("msg.le_serveur_ne_repond_pas_reessayez_dans")}
                                <button type="button" class="font-semibold cursor-pointer text-(--lc-acc)" onclick={() => track && loadLyrics(track.path)}>{$t("common.retry")}</button>
                            </div>
                        {:else if etat === "loading"}
                            <p class="py-24 text-center text-xs text-(--lc-mu)">{$t("mini.lyrics_loading")}</p>
                        {:else if lignes.length > 0}
                            <div class="h-27.5"></div>
                            {#each lignes as ligne, i (i)}
                                <button
                                    type="button"
                                    bind:this={elLignes[i]}
                                    class="block w-full text-left px-5 py-1.25 text-[17px] font-bold leading-[1.35] text-pretty origin-left cursor-pointer
                                           transition-[color,transform] duration-250 hover:text-(--lc-tx2)
                                           {i === active ? 'text-(--lc-tx) scale-104 first-letter:text-(--lc-acc)' : i < active ? 'text-(--lc-ly-passe)' : 'text-(--lc-ly)'}"
                                    title={$t("mini.jump_line")}
                                    onclick={() => seekLyrics(ligne.time)}
                                >{ligne.text || "♪"}</button>
                            {/each}
                            <div class="h-27.5"></div>
                        {:else if lyrics?.plain}
                            <p class="px-5 py-4 text-sm leading-relaxed whitespace-pre-wrap text-(--lc-tx2)">{lyrics.plain}</p>
                        {:else}
                            <p class="py-24 text-center text-xs text-(--lc-mu)">{$t("mini.lyrics_empty")}</p>
                        {/if}
                    </div>
                    {#if etat === "ready" && track}
                        <span class="shrink-0 h-6.5 flex items-center px-4 text-[10px] text-(--lc-mu2) border-t border-(--lc-trait)">
                            {lignes.length > 0 ? $t("mini.lyrics_synced") : $t("mini.lyrics_plain")}{#if lyrics && lyricsFileShown(lyrics, false)} · {$t("mini.src_file").replace("{ext}", `.${lyricsFileShown(lyrics, false)}`)}{:else if lyrics && LYRICS_SOURCES[lyrics.source]} · {$t(LYRICS_SOURCES[lyrics.source])}{/if}
                        </span>
                    {/if}
                {/if}
            </div>
        {/if}
    </div>
{/if}
</div>
