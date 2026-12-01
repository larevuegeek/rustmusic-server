<script lang="ts">
    // Épisodes à suivre, pendant qu'un podcast joue (repris de la 0.4) : les épisodes non
    // écoutés qui suivent dans l'émission ; la musique attend dessous.
    import Icon from "@iconify/svelte";

    import { lang, t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import { playEpisode } from "$lib/components/online/play";
    import { player } from "$lib/stores/player/player.store";
    import { podcastStore } from "$lib/stores/podcast/podcast.store";
    import type { Episode } from "$lib/types/response/online";

    const episodeId = $derived($player.media?.kind === "episode" ? ($player.media.episodeId ?? null) : null);

    let suite = $state<Episode[]>([]);
    let podcastId = $state<number | null>(null);
    const podcast = $derived($podcastStore.podcasts.find((p) => p.id === podcastId) ?? null);

    // L'épisode change : sa fiche (son émission), puis les épisodes qui le suivent
    $effect(() => {
        const id = episodeId;
        suite = [];
        if (id === null) return;
        (async () => {
            const { result } = await sendJson<Episode>(`/api/podcasts/episodes/${id}`);
            const pid = result?.data?.podcast_id;
            if (!pid || episodeId !== id) return;
            podcastId = pid;
            const list = (await sendJson<Episode[]>(`/api/podcasts/${pid}/episodes`)).result?.data ?? [];
            if (episodeId !== id) return;
            const i = list.findIndex((e) => e.id === id);
            suite = list.slice(i + 1).filter((e) => !e.played).slice(0, 20);
        })();
    });
</script>

{#if episodeId !== null}
    <div class="mb-6">
        <div class="flex items-center justify-between px-2 py-3">
            <div class="flex items-center gap-2.5">
                <div class="flex items-center justify-center h-6 w-6 rounded-lg bg-violet-500/12 text-violet-600 dark:text-violet-300">
                    <Icon icon="material-symbols:podcasts-rounded" width="14" />
                </div>
                <h3 class="text-[11px] font-bold uppercase tracking-[0.15em] text-violet-700 dark:text-violet-300">{$t("queue_panel.episodes_next")}</h3>
            </div>
            <span class="text-[11px] font-semibold tabular-nums text-neutral-400 dark:text-neutral-500">{suite.length.toLocaleString($lang)}</span>
        </div>

        {#if suite.length}
            <div class="flex flex-col gap-0.5">
                {#each suite as ep (ep.id)}
                    <button type="button" onclick={() => playEpisode(ep, podcast?.title ?? $player.media?.subtitle ?? "", podcast?.cover_path ?? null)}
                            class="group w-full flex items-center gap-3 px-2 py-1.5 rounded-xl text-left cursor-pointer transition-colors hover:bg-neutral-100 dark:hover:bg-white/5">
                        <span class="h-11 w-11 shrink-0 overflow-hidden rounded-sm bg-neutral-100 dark:bg-neutral-800 ring-1 ring-black/4 dark:ring-white/6">
                            <CoverImg path={podcast?.cover_path} alt="" class="h-full w-full" />
                        </span>
                        <span class="min-w-0 flex-1 flex flex-col gap-0.5">
                            <span class="truncate text-[13px] font-semibold text-neutral-800 dark:text-neutral-200" title={ep.title}>{ep.title}</span>
                            <span class="truncate text-[11px] font-medium text-neutral-500">{podcast?.title ?? ""}</span>
                        </span>
                        <Icon icon="material-symbols:play-arrow-rounded" width="20" class="shrink-0 opacity-0 group-hover:opacity-100 text-violet-600 dark:text-violet-300" />
                    </button>
                {/each}
            </div>
        {:else}
            <p class="px-2 text-[12.5px] text-neutral-500">{$t("queue_panel.episodes_none")}</p>
        {/if}
    </div>
{/if}
