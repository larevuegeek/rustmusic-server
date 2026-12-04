<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { onDestroy, onMount } from "svelte";

    import { sendJson } from "$lib/api/json";
    import { minutesSeconds } from "$lib/utils/audioChain";

    // Lecture sur l'appareil réseau choisi (UPnP/DLNA ou AirPlay) : état toutes les secondes.
    type Player = { device: { name: string; kind: string } | null; volume: number | null; radio: string | null; radio_title?: string | null; queue: string[]; index: number; playing: boolean; paused: boolean; position: number; duration: number };

    let player = $state<Player | null>(null);
    // Volume de l'appareil ; pendant qu'on déplace le curseur, sa valeur prime sur l'état
    // relu chaque seconde (sinon le curseur sauterait).
    let volumeEnCours = $state<number | null>(null);
    const volume = $derived(volumeEnCours ?? player?.volume ?? null);
    let error = $state<string | null>(null);
    let timer: ReturnType<typeof setInterval> | null = null;

    const name = (path: string) => path.split(/[\\/]/).pop() ?? path;
    const percent = $derived(player?.duration ? (player.position * 100) / player.duration : 0);

    async function refresh() {
        const { result } = await sendJson<{ player: Player }>("/api/network");
        player = result?.data?.player ?? null;
    }

    async function command(url: string, method: "POST" | "PUT" | "DELETE" = "POST", body?: unknown) {
        const { result, error: e } = await sendJson<{ player: Player }>(`/api/network${url}`, method, body);
        error = e;
        if (result?.data) player = result.data.player;
    }

    function seek(event: MouseEvent) {
        if (!player?.duration) return;
        const bar = event.currentTarget as HTMLElement;
        command("/seek", "PUT", { seconds: ((event.clientX - bar.getBoundingClientRect().left) / bar.clientWidth) * player.duration });
    }

    onMount(() => {
        refresh();
        timer = setInterval(refresh, 1000);
    });
    onDestroy(() => timer && clearInterval(timer));

    const ib = "w-9 h-9 rounded-full flex items-center justify-center cursor-pointer transition-colors text-(--lc-ic-fort) hover:bg-(--lc-survol)";
</script>

<div class="p-4 flex flex-col gap-3 min-h-0">
    {#if !player?.device}
        <p class="text-[13px] text-(--lc-mu)">{$t("ui.aucun_appareil_choisi_reglages_appareils")}</p>
    {:else}
        <p class="flex items-center gap-1.5 text-xs font-semibold text-(--lc-mu)">
            <Icon icon={player.device.kind === "airplay" ? "material-symbols-light:airplay-rounded" : "material-symbols-light:cast-rounded"} width="16" /> {player.device.name}
        </p>
        <p class="text-sm font-bold truncate">{player.radio ?? (player.queue[player.index] ? name(player.queue[player.index]) : $t("msg.rien_en_lecture"))}</p>
        {#if player.radio && player.radio_title}<p class="text-xs text-(--lc-acc) truncate">{player.radio_title}</p>{/if}
        <div class="flex items-center gap-2 font-mono text-[10.5px] tabular-nums text-(--lc-mu)">
            <span class="min-w-8 text-right">{minutesSeconds(player.position)}</span>
            <div class="group/progress flex-1 h-4 flex items-center cursor-pointer" role="slider" tabindex="-1" aria-label={$t("ui.position")}
                 aria-valuenow={Math.round(player.position)} onclick={seek} onkeydown={() => {}}>
                <div class="relative w-full h-0.75 group-hover/progress:h-1.25 rounded-full bg-(--lc-rail) transition-[height]">
                    <div class="absolute inset-y-0 left-0 rounded-full bg-(--lc-acc)" style:width="{percent}%"></div>
                </div>
            </div>
            <span class="min-w-8">{minutesSeconds(player.duration)}</span>
        </div>
        <div class="flex items-center justify-center gap-1.5">
            <button type="button" aria-label={$t("player.stop")} title={$t("player.stop")} class={ib} onclick={() => command("/stop")}><Icon icon="material-symbols-light:stop-outline-rounded" width="22" /></button>
            <button type="button" aria-label={$t("player.prev")} title={$t("player.prev")} class={ib} onclick={() => command("/previous")}><Icon icon="material-symbols-light:skip-previous-rounded" width="28" /></button>
            <button type="button" aria-label={$t("ui.lecture_pause")} class="lecteur-lecture w-11 h-11 rounded-full flex items-center justify-center cursor-pointer bg-(--lc-play) text-(--lc-play-tx) transition-transform hover:scale-105 active:scale-95"
                    onclick={() => command("/toggle")}>
                <Icon icon={player.playing && !player.paused ? "material-symbols-light:pause-rounded" : "material-symbols-light:play-arrow-rounded"} width="28" />
            </button>
            <button type="button" aria-label={$t("player.next")} title={$t("player.next")} class={ib} onclick={() => command("/next")}><Icon icon="material-symbols-light:skip-next-rounded" width="28" /></button>
            {#if volume !== null}
                <input type="range" min="0" max="100" step="1" value={volume} aria-label={$t("common.volume")} class="w-20 accent-(--lc-acc)"
                       oninput={(e) => (volumeEnCours = Number(e.currentTarget.value))}
                       onchange={async (e) => {
                           await command("/volume", "PUT", { volume: Number(e.currentTarget.value) });
                           volumeEnCours = null;
                       }} />
            {/if}
        </div>
        {#if error}<p class="text-xs text-red-500">{error}</p>{/if}
        <ul class="max-h-48 overflow-y-auto scrollbar-app -mx-2.5 text-[13px]">
            {#each player.queue as path, i (i)}
                <li>
                    <button type="button" class="w-full text-left truncate px-2.5 py-1.5 rounded-[10px] cursor-pointer {i === player.index ? 'bg-(--lc-acc)/12 text-(--lc-acc) font-semibold' : 'hover:bg-(--lc-survol)'}"
                            onclick={() => command(`/queue/${i}`)}>{name(path)}</button>
                </li>
            {/each}
        </ul>
    {/if}
</div>
