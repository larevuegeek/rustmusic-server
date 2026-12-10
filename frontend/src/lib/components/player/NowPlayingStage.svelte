<script lang="ts">
    // Panneau « En cours » (#81) : à gauche de la file ou des paroles, à la place du fond
    // flouté seul. Pochette, titre, artiste · album · année (liens), commandes, progression,
    // volume et qualité du son. Glisse depuis la gauche quand le panneau de droite glisse
    // depuis la droite ; un clic dans le vide referme, comme le fond flouté.
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";

    import { lang, t } from "$lib/i18n/i18n";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import LoadingRing from "$lib/components/ui/loader/LoadingRing.svelte";
    import PlayerProgressBar from "./PlayerProgressBar.svelte";
    import { player, playerTime } from "$lib/stores/player/player.store";
    import { couleurMorceau } from "$lib/stores/player/trackColor.store";
    import { closePanels, lyricsPanelOpened, queuePanelOpened } from "$lib/stores/ui/panels.store";
    import { stageShown } from "$lib/stores/ui/nowPlayingStage.store";
    import { dsdLabel, isDsd, minutesSeconds, readableRate } from "$lib/utils/audioChain";
    import { dateToYear } from "$lib/utils/date";

    const media = $derived($player.media);
    const track = $derived(media ? null : ($player.queue[$player.index] ?? null));
    const radio = $derived(media?.kind === "radio");
    const ouvert = $derived($stageShown && ($queuePanelOpened || $lyricsPanelOpened) && (!!track || !!media));

    const duration = $derived($playerTime.duration);
    const position = $derived($playerTime.position);
    const percent = $derived(duration > 0 ? Math.min(100, Math.max(0, (position / duration) * 100)) : 0);
    const isPlaying = $derived($player.playing);
    const enAttente = $derived(isPlaying && $player.buffering);

    // ─── Liens : artiste, album, année ───
    const lib = $derived($player.libraryId);
    const annee = $derived(dateToYear(track?.year));
    const liens = $derived(
        track
            ? [
                  { text: track.artist, href: track.library_artist_id && lib ? `/library/${lib}/artists/${track.library_artist_id}` : null, accent: true },
                  { text: track.album, href: track.album_id && lib ? `/library/${lib}/albums/${track.album_id}` : null, accent: false },
                  { text: annee, href: annee && lib ? `/library/${lib}/years?year=${annee}` : null, accent: false },
              ].filter((l) => !!l.text)
            : media?.subtitle
              ? [{ text: media.subtitle, href: null, accent: true }]
              : [],
    );
    const fermer = closePanels;
    function suivre(href: string) {
        fermer();
        goto(href);
    }

    // ─── Qualité du son (comme la ligne d'état du lecteur) ───
    const dsd = $derived(isDsd(track?.audio_format));
    const format = $derived(!track ? (media?.station?.codec ?? null) : dsd ? dsdLabel(track.sample_rate) : ((track.audio_format ?? track.extension)?.toUpperCase() ?? null));
    const qualite = $derived(
        [track?.bits_per_sample && !dsd ? `${track.bits_per_sample} bit` : null, track?.sample_rate ? readableRate(track.sample_rate, $lang) : null].filter(Boolean).join(" · "),
    );
    const debitTaille = $derived(
        [
            track?.bitrate ? `${track.bitrate} kbit/s` : media?.station?.bitrate ? `${media.station.bitrate} kbit/s` : null,
            track?.size ? $t("player.size_mb").replace("{n}", String(Math.round(track.size / 1024 / 1024))) : null,
        ]
            .filter(Boolean)
            .join(" · "),
    );

    // ─── Volume : l'icône coupe le son et le rend ───
    let avantSourdine = 0.7;
    function sourdine() {
        if ($player.volume > 0) {
            avantSourdine = $player.volume;
            player.setVolume(0);
        } else player.setVolume(avantSourdine || 0.7);
    }
    const iconeVolume = $derived($player.volume === 0 ? "material-symbols-light:volume-off-rounded" : $player.volume < 0.5 ? "material-symbols-light:volume-down-rounded" : "material-symbols-light:volume-up-rounded");

    const libelleRepetition = $derived($player.repeat === "one" ? $t("player.repeat_one") : $player.repeat === "all" ? $t("player.repeat_all") : $t("player.repeat_off"));

    const ib = "w-10 h-10 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors text-white/75 hover:text-white hover:bg-white/10 disabled:opacity-30 disabled:cursor-default";
    const gros = "w-12 h-12 shrink-0 flex items-center justify-center rounded-full cursor-pointer transition-colors text-white hover:bg-white/10";
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<section
    aria-label={$t("home.now_playing")}
    aria-hidden={!ouvert}
    inert={!ouvert}
    class="fixed left-0 top-0 z-50 h-dvh max-lg:hidden right-144 2xl:right-168 overflow-hidden text-white backdrop-blur-lg
           transition-[translate,opacity] duration-400 ease-[cubic-bezier(0.16,1,0.3,1)] motion-reduce:transition-none
           {ouvert ? 'translate-x-0 opacity-100' : '-translate-x-full opacity-0 pointer-events-none'}"
    style:--lh={$couleurMorceau.h}
    style:--ls={$couleurMorceau.s}
    style:--lc-acc="oklch(0.8 calc(0.12 * var(--ls)) var(--lh))"
    style:--lc-rail="rgb(255 255 255 / 0.16)"
    style="font-family: 'Figtree Variable', 'Inter Variable', system-ui, sans-serif;"
    onclick={(e) => { if (e.target === e.currentTarget) fermer(); }}
>
    <!-- Fond : la pochette très floutée, à peine transparente (la page floutée se devine derrière),
         sous un voile de la teinte du morceau plutôt que noir : une pochette claire ne vire plus au gris. -->
    <div class="absolute inset-0 -z-10 overflow-hidden bg-neutral-950/20 pointer-events-none">
        {#if track?.thumbnail_path}
            <CoverImg path={track.thumbnail_path} size="blur" alt="" class="absolute -inset-24 w-[calc(100%+12rem)] h-[calc(100%+12rem)] scale-125 blur-3xl saturate-200 opacity-45" />
        {:else if media?.image}
            <img src={media.image} alt="" class="absolute -inset-24 w-[calc(100%+12rem)] h-[calc(100%+12rem)] object-cover scale-125 blur-[80px] saturate-200 opacity-40" />
        {/if}
    </div>
    <div class="absolute inset-0 -z-10 pointer-events-none" style="background: oklch(0.24 calc(0.07 * var(--ls)) var(--lh) / 0.42)"></div>
    <div class="absolute inset-0 -z-10 bg-linear-to-b from-black/5 via-transparent to-black/45 pointer-events-none"></div>

    {#if track || media}
        <div class="h-full flex flex-col items-center px-12 pt-[min(72px,8vh)] pointer-events-none">
            <div class="w-full max-w-110 flex-1 min-h-0 flex flex-col items-center pointer-events-auto">
                <div class="w-[min(360px,40vh,100%)] aspect-square shrink-0 rounded-[18px] overflow-hidden bg-neutral-800 shadow-[0_30px_60px_-12px_rgba(0,0,0,0.7)] ring-1 ring-white/6">
                    {#if media}
                        {#if media.image}
                            <img src={media.image} alt="" class="w-full h-full object-cover" />
                        {:else}
                            <span class="w-full h-full flex items-center justify-center text-white/40">
                                <Icon icon={radio ? "material-symbols:radio-rounded" : "material-symbols:podcasts-rounded"} width="72" />
                            </span>
                        {/if}
                    {:else}
                        <CoverImg path={track?.thumbnail_path} size="full" alt={track?.title ?? ""} class="w-full h-full" />
                    {/if}
                </div>

                <h2 class="mt-[min(30px,3vh)] max-w-full text-[30px] max-xl:text-[26px] leading-tight font-extrabold tracking-[-0.02em] text-center line-clamp-2">
                    {track?.title ?? media?.title}
                </h2>
                {#if liens.length}
                    <p class="mt-2 max-w-full text-base font-semibold text-center truncate">
                        {#each liens as lien, i (i)}
                            {#if i > 0}<span class="mx-1.5 text-white/40" aria-hidden="true">·</span>{/if}
                            {#if lien.href}
                                <button type="button" onclick={() => lien.href && suivre(lien.href)}
                                        class="cursor-pointer hover:underline underline-offset-3 {lien.accent ? 'text-(--lc-acc)' : 'text-white/60 hover:text-white/85'}">{lien.text}</button>
                            {:else}
                                <span class={lien.accent ? "text-(--lc-acc)" : "text-white/60"}>{lien.text}</span>
                            {/if}
                        {/each}
                    </p>
                {/if}

                <!-- Commandes : le même ordre que la barre du lecteur -->
                <div class="mt-[min(30px,3vh)] flex items-center gap-2.5">
                    <button type="button" class="{ib} {$player.shuffle ? 'text-(--lc-acc)!' : ''}" title={$t("player.shuffle")} aria-label={$t("player.shuffle")}
                            aria-pressed={$player.shuffle} disabled={!!media} onclick={() => player.toggleShuffle()}>
                        <Icon icon="material-symbols-light:shuffle-rounded" width="24" />
                    </button>
                    <button type="button" class={ib} title={$t("player.back10")} aria-label={$t("player.back10")} disabled={radio}
                            onclick={() => player.seek(Math.max(0, position - 10))}>
                        <Icon icon="material-symbols-light:replay-10-rounded" width="24" />
                    </button>
                    <button type="button" class={gros} title={$t("player.prev")} aria-label={$t("player.prev")} onclick={() => player.previous()}>
                        <Icon icon="material-symbols-light:skip-previous-rounded" width="34" />
                    </button>
                    <button type="button" onclick={() => player.toggle()} aria-busy={enAttente}
                            title={enAttente ? $t("player.preparing") : isPlaying ? $t("player.pause") : $t("player.play")}
                            aria-label={isPlaying ? $t("player.pause") : $t("player.play")}
                            class="relative w-17 h-17 mx-1.5 shrink-0 flex items-center justify-center rounded-full cursor-pointer bg-white text-neutral-950
                                   shadow-[0_10px_30px_rgba(0,0,0,0.45)] transition-transform hover:scale-105 active:scale-95">
                        <Icon icon={isPlaying ? "material-symbols-light:pause-rounded" : "material-symbols-light:play-arrow-rounded"} width="38" />
                        <LoadingRing actif={enAttente} />
                    </button>
                    <button type="button" class={gros} title={$t("player.next")} aria-label={$t("player.next")} onclick={() => player.next()}>
                        <Icon icon="material-symbols-light:skip-next-rounded" width="34" />
                    </button>
                    <button type="button" class={ib} title={$t("player.fwd10")} aria-label={$t("player.fwd10")} disabled={radio}
                            onclick={() => duration && player.seek(Math.min(duration, position + 10))}>
                        <Icon icon="material-symbols-light:forward-10-rounded" width="24" />
                    </button>
                    <button type="button" class="{ib} {$player.repeat !== 'off' ? 'text-(--lc-acc)!' : ''}" title={libelleRepetition} aria-label={libelleRepetition}
                            disabled={!!media} onclick={() => player.cycleRepeat()}>
                        <Icon icon={$player.repeat === "one" ? "material-symbols-light:repeat-one-rounded" : "material-symbols-light:repeat-rounded"} width="24" />
                    </button>
                </div>

                {#if !radio}
                    <div class="mt-5 w-full flex items-center gap-3 font-mono text-xs tabular-nums text-white/60">
                        <span class="min-w-10 text-right">{minutesSeconds(position)}</span>
                        <div class="flex-1 min-w-0">
                            <PlayerProgressBar position={percent} onseek={(p) => duration && player.seek((p / 100) * duration)} />
                        </div>
                        <span class="min-w-10">{minutesSeconds(duration)}</span>
                    </div>
                {/if}

                <div class="mt-4 flex items-center gap-2.5 text-white/75">
                    <button type="button" class="w-8 h-8 rounded-full flex items-center justify-center cursor-pointer hover:text-white hover:bg-white/10"
                            onclick={sourdine} aria-label={$t("player.mute")} title={$t("player.mute")}>
                        <Icon icon={iconeVolume} width="22" />
                    </button>
                    <input type="range" min="0" max="1" step="0.01" value={$player.volume} aria-label={$t("common.volume")}
                           oninput={(e) => player.setVolume(Number((e.currentTarget as HTMLInputElement).value))}
                           class="w-38 h-1 cursor-pointer accent-white" />
                    <span class="w-9 font-mono text-[11.5px] tabular-nums text-white/55">{Math.round($player.volume * 100)} %</span>
                </div>
            </div>

            <!-- Qualité du son -->
            {#if format || qualite || debitTaille}
                <div class="pointer-events-auto mb-6 mt-4 flex flex-wrap items-center justify-center gap-2.5 text-xs text-white/60">
                    {#if format}<span class="h-5.5 px-1.75 flex items-center rounded-md text-[10.5px] font-extrabold tracking-[0.06em] bg-white/12 text-white">{format}</span>{/if}
                    {#if qualite}<span class="font-mono text-white/85">{qualite}</span>{/if}
                    {#if qualite && debitTaille}<span class="text-white/25" aria-hidden="true">|</span>{/if}
                    {#if debitTaille}<span class="font-mono">{debitTaille}</span>{/if}
                </div>
            {/if}
        </div>
    {/if}
</section>
