<script lang="ts">
    // Carte « En cours de lecture » des panneaux File et Paroles (repris de la 0.4).
    // Posée sur leur fond sombre flouté.
    import Icon from "@iconify/svelte";

    import { t } from "#lib/i18n/i18n.ts";
    import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
    import { player, playerTime } from "#lib/stores/player/player.store.ts";
    import { minutesSeconds } from "#lib/utils/audioChain.ts";

    const media = $derived($player.media);
    const track = $derived(media ? null : ($player.queue[$player.index] ?? null));
    const titre = $derived(media?.title ?? track?.title ?? "");
    const artiste = $derived(media ? (media.subtitle ?? "") : (track?.artist ?? $t("common.unknown_artist")));
    const duree = $derived(media ? $playerTime.duration : (track?.duration ?? 0));
    const playing = $derived($player.playing);
</script>

{#if track || media}
    <div>
        <div class="mb-3 flex items-center gap-2.5">
            <div class="relative flex h-2.5 w-2.5 items-center justify-center">
                <span class="absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-40 {playing ? 'animate-ping motion-reduce:animate-none' : ''}"></span>
                <span class="relative inline-flex h-2 w-2 rounded-full bg-emerald-500 shadow-[0_0_6px_rgba(16,185,129,0.6)]"></span>
            </div>
            <h3 class="text-[11px] font-bold uppercase tracking-[0.15em] text-emerald-300">
                {$t("home.now_playing")}
            </h3>
        </div>

        <div
            class="group relative flex items-center gap-4 rounded-2xl p-3.5 border transition-all duration-400
                   bg-white/8 backdrop-blur-md border-white/12 shadow-[0_2px_12px_rgba(0,0,0,0.3)]"
        >
            <!-- Lueur derrière la carte au survol -->
            <div class="decor-flou absolute -inset-1 rounded-2xl opacity-0 group-hover:opacity-100 bg-linear-to-r blur-xl transition-opacity duration-500 pointer-events-none
                        from-emerald-400/15 via-emerald-400/5 to-transparent"></div>

            <div class="relative h-16 w-16 shrink-0 overflow-hidden rounded-md bg-neutral-100 dark:bg-neutral-800
                        shadow-[0_2px_12px_rgba(0,0,0,0.4)] ring-1 ring-white/10">
                {#if media}
                    {#if media.image}
                        <img src={media.image} alt="" class="h-full w-full object-cover" />
                    {:else}
                        <span class="h-full w-full flex items-center justify-center text-neutral-400">
                            <Icon icon={media.kind === "radio" ? "material-symbols:radio-rounded" : media.kind === "file" ? "material-symbols:audio-file-outline-rounded" : "material-symbols:podcasts-rounded"} width="26" />
                        </span>
                    {/if}
                {:else}
                    <CoverImg path={track?.thumbnail_path} alt={titre} class="h-full w-full" />
                {/if}
            </div>

            <div class="relative min-w-0 flex-1 flex flex-col justify-center gap-0.5">
                <span class="truncate text-[14px] font-bold leading-tight text-white" title={titre}>{titre}</span>
                <span class="truncate text-[12px] font-medium text-white/70">{artiste}</span>
            </div>

            <div class="shrink-0 flex flex-col items-end justify-center gap-2.5 pr-1">
                {#if playing}
                    <div class="flex items-end gap-0.75 h-5" aria-hidden="true">
                        <span class="w-0.75 rounded-full bg-emerald-500 animate-[lc-eq-1_0.8s_ease-in-out_infinite] motion-reduce:animate-none motion-reduce:h-2.5"></span>
                        <span class="w-0.75 rounded-full bg-emerald-500 animate-[lc-eq-2_0.6s_ease-in-out_infinite_0.1s] motion-reduce:animate-none motion-reduce:h-3.5"></span>
                        <span class="w-0.75 rounded-full bg-emerald-500 animate-[lc-eq-3_0.7s_ease-in-out_infinite_0.2s] motion-reduce:animate-none motion-reduce:h-2"></span>
                        <span class="w-0.75 rounded-full bg-emerald-500/60 animate-[lc-eq-1_0.9s_ease-in-out_infinite_0.15s] motion-reduce:animate-none motion-reduce:h-3"></span>
                    </div>
                {:else}
                    <Icon icon="mynaui:pause" width="18" height="18" class="text-white/60" />
                {/if}
                {#if duree}
                    <span class="text-[11px] font-semibold tabular-nums text-white/60">{minutesSeconds(duree)}</span>
                {/if}
            </div>
        </div>
    </div>
{/if}
