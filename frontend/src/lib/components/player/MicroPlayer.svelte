<script lang="ts">
    // Micro-lecteur (repris de la 0.4) : la pochette seule ; au survol, les commandes
    // par-dessus. La molette règle le volume. La fenêtre d'incrustation se redimensionne
    // d'elle-même ; dans l'onglet, un carré au milieu.
    import Icon from "@iconify/svelte";
    import { fade } from "svelte/transition";

    import { t } from "#lib/i18n/i18n.ts";
    import LoadingRing from "#lib/components/ui/loader/LoadingRing.svelte";
    import MiniVolume from "./MiniVolume.svelte";
    import PlayerProgressBar from "./PlayerProgressBar.svelte";
    import { player, playerTime } from "#lib/stores/player/player.store.ts";
    import { volumeWheel } from "#lib/utils/volumeWheel.ts";
    import { couleurMorceau } from "#lib/stores/player/trackColor.store.ts";
    import { exitMicroPlayer } from "#lib/stores/ui/miniPlayer.store.ts";
    import { minutesSeconds } from "#lib/utils/audioChain.ts";
    import { motion } from "#lib/utils/motion.ts";
    import { coverUrl } from "#lib/utils/cover.ts";

    let { fenetre = false, onclose }: { fenetre?: boolean; onclose: () => void } = $props();

    const NO_COVER = "/images/no-cd.png";

    const media = $derived($player.media);
    const track = $derived(media ? null : ($player.queue[$player.index] ?? null));
    const hasTrack = $derived(!!track || !!media);
    const coverSrc = $derived(
        coverUrl(track?.thumbnail_path, "full") ?? media?.image ?? NO_COVER,
    );
    const isPlaying = $derived($player.playing);
    const waiting = $derived(isPlaying && $player.buffering);
    const duration = $derived($playerTime.duration);
    const position = $derived($playerTime.position);
    const percent = $derived(duration ? Math.min(100, Math.max(0, (position / duration) * 100)) : 0);
    const volume = $derived(Math.round($player.volume * 100));
    const volumeIcon = $derived(volume === 0 ? "material-symbols:volume-off-rounded" : volume < 50 ? "material-symbols:volume-down-rounded" : "material-symbols:volume-up-rounded");

    // Molette : volume, avec le niveau affiché un instant.
    let volumeHint = $state(false);
    let hintTimer: ReturnType<typeof setTimeout> | null = null;
    function showVolume() {
        volumeHint = true;
        if (hintTimer) clearTimeout(hintTimer);
        hintTimer = setTimeout(() => (volumeHint = false), 900);
    }

    const topButton = "w-7 h-7 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-white/85 hover:text-white hover:bg-white/15";
    const sideButton = "w-10 h-10 flex items-center justify-center rounded-full cursor-pointer transition-colors text-white hover:bg-white/15";
</script>

<div
    class="lecteur group overflow-hidden select-none bg-black
           {fenetre ? 'fixed inset-0' : 'fixed inset-x-0 top-1/2 -translate-y-1/2 mx-auto w-60 h-60 rounded-[18px] shadow-[0_30px_80px_rgba(0,0,0,0.4)]!'}"
    style:--lh={$couleurMorceau.h}
    style:--ls={$couleurMorceau.s}
    role="presentation"
    use:volumeWheel={showVolume}
>
    <img src={coverSrc} alt="" class="absolute inset-0 w-full h-full object-cover pointer-events-none"
         onerror={(e) => ((e.currentTarget as HTMLImageElement).src = NO_COVER)} />

    <!-- Voile et commandes au survol ; au clavier seulement pour le focus : un bouton cliqué le garde -->
    <div class="absolute inset-0 flex flex-col opacity-0 group-hover:opacity-100 has-[:focus-visible]:opacity-100 transition-opacity duration-200
                bg-[linear-gradient(to_bottom,rgba(0,0,0,0.7),rgba(0,0,0,0.5)_35%,rgba(0,0,0,0.5)_65%,rgba(0,0,0,0.75))]">
        <div class="flex items-center gap-0.5 p-1.5">
            {#if hasTrack && media?.kind !== "radio"}
                <span class="flex-1 pl-1.5 font-mono text-[10px] tabular-nums text-white/80">{minutesSeconds(position)} / {minutesSeconds(duration)}</span>
            {:else}
                <span class="flex-1"></span>
            {/if}
            <button type="button" class={topButton} title={$t("mini.back_to_mini")} aria-label={$t("mini.back_to_mini")} onclick={() => exitMicroPlayer()}>
                <Icon icon="material-symbols-light:open-in-full-rounded" width="16" />
            </button>
            <button type="button" class="{topButton} hover:bg-[#c42b1c]!" title={$t("common.close")} aria-label={$t("common.close")} onclick={onclose}>
                <Icon icon="material-symbols-light:close-rounded" width="18" />
            </button>
        </div>

        <div class="flex-1 flex items-center justify-center gap-1.5">
            <button type="button" class={sideButton} title={$t("player.prev")} aria-label={$t("player.prev")} onclick={() => player.previous()}>
                <Icon icon="material-symbols:skip-previous-rounded" width="28" />
            </button>
            <button type="button"
                    class="relative w-14 h-14 flex items-center justify-center rounded-full cursor-pointer transition-transform hover:scale-105 active:scale-95 bg-white/92 text-black shadow-[0_6px_18px_rgba(0,0,0,0.4)]"
                    title={waiting ? $t("player.preparing") : isPlaying ? $t("player.pause") : $t("player.play")}
                    aria-label={isPlaying ? $t("player.pause") : $t("player.play")}
                    aria-busy={waiting}
                    onclick={() => player.toggle()}>
                <Icon icon={isPlaying ? "material-symbols:pause-rounded" : "material-symbols:play-arrow-rounded"} width="32" />
                <LoadingRing actif={waiting} />
            </button>
            <button type="button" class={sideButton} title={$t("player.next")} aria-label={$t("player.next")} onclick={() => player.next()}>
                <Icon icon="material-symbols:skip-next-rounded" width="28" />
            </button>
        </div>

        <!-- Timeline du morceau, et le volume à droite -->
        <div class="flex items-center gap-1.5 pl-3 pr-1.5 pb-3.5">
            <div class="flex-1 min-w-0">
                {#if media?.kind !== "radio"}
                    <PlayerProgressBar position={percent} disabled={!duration} onseek={(p) => duration && player.seek((p / 100) * duration)} />
                {/if}
            </div>
            <MiniVolume buttonClass={topButton} placement="above" forceVertical />
        </div>
    </div>

    <!-- Niveau du volume, le temps d'un tour de molette -->
    {#if volumeHint}
        <div class="absolute top-2.5 left-1/2 -translate-x-1/2 flex items-center gap-1.5 px-2.5 h-7 rounded-full bg-black/70 text-white pointer-events-none"
             transition:fade={{ duration: motion(120) }}>
            <Icon icon={volumeIcon} width="15" />
            <span class="font-mono text-[11px] tabular-nums">{volume}</span>
        </div>
    {/if}

    <!-- Progression au repos ; au survol, la timeline prend le relais -->
    {#if hasTrack && media?.kind !== "radio"}
        <div class="absolute inset-x-0 bottom-0 h-0.75 bg-white/20 pointer-events-none group-hover:opacity-0 transition-opacity">
            <div class="h-full bg-(--lc-play)" style:width="{percent}%"></div>
        </div>
    {/if}
</div>
