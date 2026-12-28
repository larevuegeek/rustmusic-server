<script lang="ts">
    import { errorText, t } from "#lib/i18n/i18n.ts";
    import Icon from "@iconify/svelte";
    import { onDestroy, onMount } from "svelte";

    import { askAirplayCode } from "#lib/actions/airplay/AirplayPairingAction.ts";
    import { sendJson } from "#lib/api/json.ts";
    import RemoteTransport from "#lib/components/player/RemoteTransport.svelte";
    import { outputStore, rendererKind } from "#lib/stores/audio/output.store.ts";
    import { fileLabel } from "#lib/utils/trackPath.ts";

    // Lecture sur l'appareil réseau choisi (UPnP/DLNA ou AirPlay) : état toutes les secondes.
    type Player = { device: { id: string; name: string; kind: "upnp" | "airplay"; airplay2?: boolean } | null; volume: number | null; radio: string | null; radio_title?: string | null; queue: string[]; index: number; playing: boolean; paused: boolean; position: number; duration: number; converted?: string | null; error?: { code: string; message: string } | null };

    let player = $state<Player | null>(null);
    let error = $state<string | null>(null);
    let timer: ReturnType<typeof setInterval> | null = null;

    const name = fileLabel;
    // Pourquoi l'appareil ne joue pas (AirPlay 2)
    const refus = $derived(player?.error ? (errorText(player.error.code) ?? player.error.message) : null);

    async function refresh() {
        const { result } = await sendJson<{ player: Player }>("/api/network");
        // Une panne d'une seconde ne fait pas disparaître l'appareil
        if (result?.data) player = result.data.player;
        if (player?.device) outputStore.deviceRead(player.device);
    }

    /** L'appareil a oublié l'association : un nouveau code, puis la lecture reprend. */
    async function pair() {
        if (!player?.device) return;
        const outcome = await askAirplayCode(player.device);
        if (outcome === "airplay1") await command("/device", "PUT", { id: player.device.id, airplay1: true });
        if (outcome && !error && player.queue.length > 0) await command(`/queue/${player.index}`);
    }

    async function command(url: string, method: "POST" | "PUT" | "DELETE" = "POST", body?: unknown) {
        const { result, error: e } = await sendJson<{ player: Player }>(`/api/network${url}`, method, body);
        error = e;
        if (result?.data) player = result.data.player;
    }

    onMount(() => {
        refresh();
        timer = setInterval(refresh, 1000);
    });
    onDestroy(() => timer && clearInterval(timer));
</script>

<div class="p-4 flex flex-col gap-3 min-h-0">
    {#if !player?.device}
        <p class="text-[13px] text-(--lc-mu)">{$t("ui.aucun_appareil_choisi_reglages_appareils")}</p>
    {:else}
        <p class="flex items-center gap-1.5 text-xs font-semibold text-(--lc-mu)">
            <Icon icon={player.device.kind === "airplay" ? "material-symbols-light:airplay-rounded" : "material-symbols-light:cast-rounded"} width="16" class="shrink-0" /> <span class="truncate">{player.device.name}</span>
            {#if player.device.kind === "airplay"}<span class="shrink-0 font-normal">· {rendererKind(player.device)}</span>{/if}
            {#if player.converted && player.playing}
                <span class="ml-auto shrink-0 px-2 py-0.5 rounded-full border border-(--lc-trait) text-[11px]" title={$t("pipeline.converted_desc")}>{player.converted}</span>
            {/if}
        </p>
        <p class="text-sm font-bold truncate">{player.radio ?? (player.queue[player.index] ? name(player.queue[player.index]) : $t("msg.rien_en_lecture"))}</p>
        {#if player.radio && player.radio_title}<p class="text-xs text-(--lc-acc) truncate">{player.radio_title}</p>{/if}
        <RemoteTransport position={player.position} duration={player.duration} playing={player.playing && !player.paused}
                         volume={player.volume} volumeMax={100} {command} />
        {#if error ?? refus}<p role="alert" class="text-xs leading-normal text-red-600 dark:text-red-400">{error ?? refus}</p>{/if}
        {#if player.error?.code === "airplay_pairing_required"}
            <button type="button" class="self-start h-8 px-3 rounded-lg border border-(--lc-trait) text-[13px] font-semibold cursor-pointer hover:bg-(--lc-survol)"
                    onclick={pair}>{$t("server.airplay2_enter_code")}</button>
        {/if}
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
