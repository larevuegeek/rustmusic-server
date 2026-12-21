<script lang="ts">
    // Onglet File du panneau de droite (#71) : le titre en cours, puis la suite, à réordonner
    // par la poignée, à retirer, ou à vider ; les précédents au-dessus, repliés (#111). Le panneau (fond, sélecteur, fermer) est SidePanel.
    import Icon from "@iconify/svelte";
    import { tick } from "svelte";

    import { lang, t, tc } from "$lib/i18n/i18n";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import NowPlayingCard from "$lib/components/player/NowPlayingCard.svelte";
    import QueuePast from "$lib/components/player/QueuePast.svelte";
    import PodcastQueueList from "$lib/components/player/PodcastQueueList.svelte";
    import StageToggle from "$lib/components/player/StageToggle.svelte";
    import { queuePastOpen, toggleQueuePast } from "$lib/stores/ui/queuePast.store";
    import { stageShown } from "$lib/stores/ui/nowPlayingStage.store";
    import { player, playerTime } from "$lib/stores/player/player.store";
    import { FollowCurrent } from "$lib/utils/followCurrent.svelte";
    import { minutesSeconds } from "$lib/utils/audioChain";
    import { listenDuration } from "$lib/utils/date";

    type Status = "playing" | "paused" | "idle";
    const status = $derived<Status>($player.playing ? "playing" : $player.index >= 0 || $player.media ? "paused" : "idle");

    // `label` : clé de traduction, résolue à l'affichage.
    const STATUS: Record<Status, { label: string; class: string }> = {
        playing: { label: "queue_panel.status_playing", class: "bg-emerald-400/20 text-emerald-300" },
        paused: { label: "home.paused", class: "bg-white/10 text-white/65" },
        idle: { label: "player.inactive", class: "bg-white/10 text-white/65" },
    };

    const queue = $derived($player.queue);
    const currentIndex = $derived($player.index);
    const currentTrack = $derived(queue[currentIndex] ?? null);
    const hasCurrent = $derived(!!currentTrack || !!$player.media);
    const upcoming = $derived(currentIndex > -1 ? queue.slice(currentIndex + 1) : queue);

    // En-tête (#96) : ce qui reste à écouter, morceau en cours compris, moins la part déjà écoutée.
    const left = $derived(currentTrack ? queue.slice(currentIndex) : queue);
    const total = $derived(left.length);
    const heard = $derived(currentTrack && !$player.media ? Math.min($playerTime.position, currentTrack.duration ?? 0) : 0);
    const remaining = $derived(left.reduce((sum, track) => sum + (track.duration ?? 0), 0) - Math.max(0, heard));

    // Une file de milliers de titres : on en montre un lot, la suite à la demande.
    const LOT = 150;
    let affiches = $state(LOT);
    const visibles = $derived(upcoming.slice(0, affiches));

    // ─── Titres précédents : quatre restent visibles au-dessus de celui en cours ───
    const past = $derived(currentTrack && !$player.media ? currentIndex : 0);
    const pastShown = $derived($queuePastOpen && past > 0);
    const follow = new FollowCurrent(() => 4 * 66 + 20);
    let pastWas: boolean | null = null;
    $effect(() => {
        void currentIndex;
        const open = pastShown;
        if (open) follow.place(pastWas === true, pastWas !== true);
        else if (pastWas) follow.reset();
        pastWas = open;
    });

    function playAt(index: number) {
        player.jump(index);
        if (pastShown) void tick().then(() => follow.place(true, true));
    }

    // ─── Glisser-déposer par la poignée (elle capture le pointeur) ───
    let dragFrom = $state<number | null>(null);
    let dragOver = $state<number | null>(null);
    const isDragging = $derived(dragFrom !== null);

    const toReal = (i: number) => (currentIndex > -1 ? currentIndex + 1 : 0) + i;

    function handleGrab(e: PointerEvent, i: number) {
        if (e.button !== 0) return;
        e.preventDefault();
        dragFrom = i;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    }

    function handleMove(e: PointerEvent) {
        if (dragFrom === null) return;
        const row = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-qi]") as HTMLElement | null;
        if (row) {
            const idx = Number(row.dataset.qi);
            if (!Number.isNaN(idx)) dragOver = idx;
        }
    }

    function handleRelease() {
        if (dragFrom !== null && dragOver !== null && dragFrom !== dragOver) player.move(toReal(dragFrom), toReal(dragOver));
        dragFrom = null;
        dragOver = null;
    }
</script>

<!-- Ligne d'outils de l'onglet -->
<div class="relative z-20 flex items-center justify-between gap-3 px-6 py-3 border-b border-white/8">
    <div class="flex items-center gap-3 min-w-0">
        <div class="w-9 h-9 rounded-xl bg-white/10 backdrop-blur-md flex items-center justify-center shrink-0">
            <Icon icon="lucide:list-music" width={17} class="text-white" />
        </div>
        <div class="min-w-0">
            <h2 class="text-sm font-semibold text-white">{$t("queue_panel.title")}</h2>
            <div class="flex items-center gap-1.5 mt-0.5 text-[10px] text-white/60">
                <span class="tabular-nums">{$tc(total, "queue_panel.tracks_one", "queue_panel.tracks_n", {}, true)}{remaining >= 30 ? ` · ${listenDuration(remaining, $t)}` : ""}</span>
                <span class="inline-flex items-center gap-1 px-1.5 py-px rounded font-medium {STATUS[status].class}">
                    {#if status === "playing"}
                        <span class="relative flex h-1.5 w-1.5">
                            <span class="absolute inline-flex h-full w-full animate-ping motion-reduce:animate-none rounded-full bg-emerald-400 opacity-60"></span>
                            <span class="relative inline-flex h-1.5 w-1.5 rounded-full bg-emerald-400"></span>
                        </span>
                    {/if}
                    {$t(STATUS[status].label)}
                </span>
            </div>
        </div>
    </div>

    <div class="flex items-center gap-1 shrink-0">
        <StageToggle />
        {#if queue.length > 0}
            <button
                type="button"
                onclick={() => player.clear()}
                class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer text-white/60 hover:text-red-300 hover:bg-red-500/15 transition-colors"
                aria-label={$t("queue_panel.clear")}
                title={$t("queue_panel.clear")}
            >
                <Icon icon="mynaui:trash" width={16} />
            </button>
        {/if}
    </div>
</div>

{#if past > 0}
    <button type="button" aria-expanded={$queuePastOpen} onclick={toggleQueuePast}
            class="relative z-20 shrink-0 w-full h-11 px-6 flex items-center justify-between cursor-pointer border-b border-white/6 hover:bg-white/6 transition-colors">
        <span class="flex items-center gap-2 text-white/70">
            <span class="text-[11px] font-bold uppercase tracking-[0.15em]">{$t("queue_panel.past")}</span>
            <Icon icon="lucide:chevron-down" width="14" class="transition-transform duration-200 {$queuePastOpen ? 'rotate-180' : ''}" />
        </span>
        <span class="text-[11px] font-semibold tabular-nums text-white/55">{$tc(past, "queue_panel.upcoming_one", "queue_panel.upcoming_n", {}, true)}</span>
    </button>
{/if}

<div bind:this={follow.box} onscroll={follow.scrolled} class="scrollbar-app relative flex-1 min-h-0 overflow-y-auto px-4 pb-16">
    {#if pastShown}<QueuePast onplay={playAt} />{/if}
    <!-- Le panneau « En cours » à gauche montre déjà le morceau : la file commence à « À suivre ». -->
    {#if hasCurrent && (!$stageShown || pastShown)}
        <div bind:this={follow.card} class="mt-4 mb-6 px-2">
            <NowPlayingCard variant="blur" />
        </div>
    {/if}

    <!-- Épisodes à suivre (quand un podcast joue) -->
    <PodcastQueueList />

    {#if upcoming.length > 0}
        <div class="sticky top-0 z-10 mb-1 mt-2 flex items-center justify-between px-2 py-3 bg-black/20 backdrop-blur-xl rounded-xl">
            <div class="flex items-center gap-2.5">
                <div class="flex items-center justify-center h-6 w-6 rounded-lg bg-white/10">
                    <Icon icon="mynaui:list" width="14" height="14" class="text-white/60" />
                </div>
                <h3 class="text-[11px] font-bold uppercase tracking-[0.15em] text-white/70">
                    {$player.media?.kind === "episode" ? $t("queue_panel.music_waiting") : $t("queue_panel.up_next")}
                </h3>
            </div>
            <span class="text-[11px] font-semibold tabular-nums text-white/50">
                {$tc(upcoming.length, "queue_panel.upcoming_one", "queue_panel.upcoming_n", {}, true)}
            </span>
        </div>

        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="flex flex-col w-full gap-0.5" onpointermove={handleMove} onpointerup={handleRelease} onpointercancel={() => { dragFrom = null; dragOver = null; }}>
            {#each visibles as track, i (toReal(i) + ":" + track.id)}
                <div
                    data-qi={i}
                    class="group relative flex items-center gap-3 rounded-xl p-2.5 transition-all duration-300 ease-out hover:bg-white/6
                           {dragFrom === i ? 'opacity-20 scale-[0.97] blur-[1px]' : ''}
                           {isDragging && dragOver === i && dragFrom !== i ? 'translate-y-1 bg-emerald-400/10!' : ''}
                           {isDragging && dragFrom !== i && dragOver !== i ? 'opacity-60' : ''}"
                    style="animation: lc-entree 0.3s ease-out {Math.min(i * 0.04, 0.4)}s both;"
                >
                    {#if isDragging && dragOver === i && dragFrom !== i}
                        <div class="absolute -top-px left-3 right-3 h-0.5 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.6)]"></div>
                    {/if}

                    <!-- Poignée -->
                    <div
                        role="presentation"
                        title={$t("mini.move")}
                        class="absolute left-0 z-10 flex h-full w-7 cursor-grab items-center justify-center opacity-0 group-hover:opacity-100
                               transition-all duration-200 {isDragging ? 'opacity-100!' : ''} active:cursor-grabbing touch-none"
                        onpointerdown={(e) => handleGrab(e, i)}
                    >
                        <Icon icon="radix-icons:drag-handle-dots-2" width="14" height="14"
                              class="pointer-events-none transition-colors duration-200 text-white/40 {isDragging && dragFrom === i ? 'text-emerald-300! scale-110' : ''}" />
                    </div>

                    <span class="ml-2 w-5 text-center text-[11px] font-semibold tabular-nums text-white/45 transition-opacity duration-200 group-hover:opacity-0 {isDragging ? 'opacity-0' : ''}">
                        {i + 1}
                    </span>

                    <button type="button" class="flex min-w-0 flex-1 items-center gap-3 text-left cursor-pointer" onclick={() => playAt(toReal(i))} title={track.title}>
                        <span class="h-11 w-11 shrink-0 overflow-hidden rounded-sm bg-white/10 ring-1 ring-white/10 shadow-[0_2px_8px_rgba(0,0,0,0.25)]">
                            <CoverImg path={track.thumbnail_path} alt={track.title} class="h-full w-full" />
                        </span>
                        <span class="min-w-0 flex-1 flex flex-col justify-center gap-0.5">
                            <span class="truncate text-[13px] font-semibold text-white/90 group-hover:text-white transition-colors duration-200">
                                {track.title}
                            </span>
                            <span class="truncate text-[11px] font-medium text-white/55">{track.artist ?? $t("common.unknown_artist")}</span>
                        </span>
                    </button>

                    <div class="flex shrink-0 items-center gap-2">
                        <span class="w-10 text-right text-[11px] font-semibold tabular-nums text-white/45 transition-opacity duration-200 group-hover:opacity-0">
                            {minutesSeconds(track.duration)}
                        </span>
                        <button
                            type="button"
                            onclick={() => player.remove(toReal(i))}
                            class="flex h-7 w-7 items-center justify-center rounded-lg cursor-pointer opacity-0 group-hover:opacity-100 focus-visible:opacity-100
                                   bg-white/8 text-white/70 hover:bg-red-500/20 hover:text-red-300 transition-all duration-200"
                            title={$t("queue_panel.remove")}
                            aria-label={$t("queue_panel.remove")}
                        >
                            <Icon icon="mynaui:trash" width="13" height="13" />
                        </button>
                    </div>
                </div>
            {/each}
        </div>
        {#if upcoming.length > affiches}
            <button type="button" class="mt-2 w-full rounded-xl py-2.5 text-[12px] font-semibold cursor-pointer text-white/65 hover:text-white hover:bg-white/6 transition-colors"
                    onclick={() => (affiches += LOT)}>
                {$t("server.show_more").replace("{n}", Math.min(LOT, upcoming.length - affiches).toLocaleString($lang))}
            </button>
        {/if}
    {/if}

    {#if upcoming.length === 0}
        {#if !hasCurrent}
            <div class="flex h-72 flex-col items-center justify-center text-center mt-12">
                <div class="relative mb-6">
                    <div class="flex h-24 w-24 items-center justify-center rounded-3xl bg-white/6 border border-white/8">
                        <Icon icon="mynaui:music" width="40" height="40" class="text-white/40" />
                    </div>
                    <div class="absolute -inset-3 rounded-[28px] border border-white/5"></div>
                    <div class="absolute -inset-6 rounded-4xl border border-white/3"></div>
                </div>
                <h3 class="text-[15px] font-bold text-white">{$t("queue_panel.empty_title")}</h3>
                <p class="mt-2.5 text-[13px] leading-relaxed text-white/60 max-w-55">{$t("queue_panel.empty_desc")}</p>
            </div>
        {:else}
            <div class="flex h-52 flex-col items-center justify-center text-center mt-8">
                <div class="flex h-14 w-14 items-center justify-center rounded-2xl mb-4 bg-white/6 border border-white/8">
                    <Icon icon="mynaui:music" width="24" height="24" class="text-white/50" />
                </div>
                <h3 class="text-[13px] font-bold text-white/85">{$t("queue_panel.no_next_title")}</h3>
                <p class="mt-1.5 text-[12px] text-white/55">{$t("queue_panel.no_next_desc")}</p>
            </div>
        {/if}
    {/if}
</div>
