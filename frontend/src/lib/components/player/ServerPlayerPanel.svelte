<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { onDestroy, onMount } from "svelte";
    import { scale } from "svelte/transition";

    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import NetworkPlayerSection from "$lib/components/player/NetworkPlayerSection.svelte";
    import { sendJson } from "$lib/api/json";
    import { serverPanel } from "$lib/stores/ui/panels.store";
    import { minutesSeconds } from "$lib/utils/audioChain";
    import { motion } from "$lib/utils/motion";
    import type { TrackListRow } from "$lib/types/response/library";
    import type { AudioSpec, HardwareFormat, HardwareSample, LocalSnapshot, PlaybackChain } from "$lib/types/response/output";

    // Télécommande de la lecture sur le serveur : sa carte son (état en direct, SSE) ou l'appareil
    // du réseau. Posée sur le bord haut du dock, dans le style de ses menus (0.4).
    // La carte son du serveur est réservée aux administrateurs : les autres n'ont que l'appareil réseau.
    let { admin = false }: { admin?: boolean } = $props();

    let snapshot = $state<LocalSnapshot>({ status: null, queue: null });
    let rows = $state<Map<string, TrackListRow>>(new Map());
    let error = $state<string | null>(null);
    let source: EventSource | null = null;

    const target = $derived(admin ? ($serverPanel ?? "local") : "network");
    const status = $derived(snapshot.status);
    const current = $derived(status?.path ? rows.get(status.path) ?? null : null);
    const hw = $derived(status?.hardware ?? null);
    // Radio en cours : la station, le morceau qu'elle annonce, pas de position dans un direct.
    const radio = $derived(snapshot.radio ?? null);
    // Format réellement ouvert sur la carte son (conteneur, et ce que le pilote a imposé), en infobulle.
    const CONTENEURS: Record<HardwareSample, string> = {
        S16Le: "S16_LE",
        S24Packed: "S24_3LE",
        S24In32Low: "S24_LE",
        S32Le: "S32_LE",
        F32Le: "FLOAT_LE",
    };
    function conteneur(format: HardwareFormat): string {
        const nom = `${CONTENEURS[format.sample] ?? format.sample} · ${format.channels} ch`;
        return format.note ? `${nom} — ${format.note}` : nom;
    }
    // Ce que le lecteur fait du fichier avant la carte son (karbon-audio `PlaybackChain`).
    const khz = (hz: number) => `${(hz / 1000).toLocaleString()} kHz`;
    function format(spec: AudioSpec): string {
        if (spec.format === "Dsd") return `DSD${Math.round(spec.sample_rate / 44_100)}`;
        const bits = spec.format === "Float" ? "32 bit float" : `${spec.format.Int.bits} bit`;
        return `${bits} · ${khz(spec.sample_rate)}`;
    }
    function etapes(chain: PlaybackChain): string[] {
        const liste = [`${chain.codec ?? ""} ${format(chain.decoded)}`.trim()];
        if (chain.dsd_to_pcm) liste.push($t("pipeline.chain_dsd_pcm", { rate: khz(chain.dsd_to_pcm) }));
        if (chain.downmixed) liste.push($t("pipeline.chain_downmix"));
        if (chain.expanded_to) liste.push($t("pipeline.chain_expanded", { n: chain.expanded_to }));
        if (chain.resampled_from) liste.push($t("pipeline.chain_resampled", { rate: khz(chain.resampled_from) }));
        if (chain.replay_gain_db !== null) liste.push($t("pipeline.chain_replay_gain", { db: `${chain.replay_gain_db > 0 ? "+" : ""}${chain.replay_gain_db.toFixed(1)}` }));
        return liste;
    }
    const chain = $derived(status?.chain ?? null);
    const chaine = $derived(chain ? etapes(chain).join(" → ") : "");
    const percent = $derived(status?.duration_seconds ? (status.position_seconds * 100) / status.duration_seconds : 0);

    // Les fiches des fichiers de la file, pour titres et pochettes
    async function resolve(paths: string[]) {
        const missing = paths.filter((p) => !rows.has(p));
        if (!missing.length) return;
        const { result } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths: missing });
        const next = new Map(rows);
        for (const row of result?.data ?? []) next.set(row.path, row);
        rows = next;
    }

    onMount(() => {
        if (!admin) return;
        source = new EventSource("/api/local/events");
        source.onmessage = (event) => {
            snapshot = JSON.parse(event.data);
            error = snapshot.status?.last_error ?? null;
            resolve((snapshot.queue?.items ?? []).map((i) => i.path));
        };
        source.onerror = () => (error = $t("msg.etat_du_serveur_indisponible_session_exp"));
    });
    onDestroy(() => source?.close());

    async function command(url: string, method: "POST" | "PUT" | "DELETE" = "POST", body?: unknown) {
        const { result, error: e } = await sendJson<LocalSnapshot>(`/api/local${url}`, method, body);
        if (e) error = e;
        else if (result?.data) snapshot = result.data;
    }

    function seek(event: MouseEvent) {
        if (!status?.duration_seconds) return;
        const bar = event.currentTarget as HTMLElement;
        const ratio = (event.clientX - bar.getBoundingClientRect().left) / bar.clientWidth;
        command("/seek", "PUT", { seconds: ratio * status.duration_seconds });
    }

    const name = (path: string) => rows.get(path)?.title ?? path.split(/[\\/]/).pop() ?? path;
    const ib = "w-9 h-9 rounded-full flex items-center justify-center cursor-pointer transition-colors text-(--lc-ic-fort) hover:bg-(--lc-survol)";
</script>

<div
    class="absolute bottom-full right-2 mb-2 z-50 w-96 max-w-[calc(100vw-1.5rem)] max-h-[70vh] flex flex-col overflow-hidden rounded-[16px] border
           bg-(--lc-menu) border-(--lc-menu-bd) shadow-[0_18px_40px_rgba(0,0,0,0.35)] text-(--lc-tx)"
    role="dialog"
    aria-label={$t("server.play_server")}
    transition:scale={{ duration: motion(120), start: 0.97 }}
>
    <header class="flex items-center gap-2 px-4 pt-3.5 pb-3 border-b border-(--lc-menu-bd) bg-linear-to-b from-(--lc-acc)/10 to-transparent">
        <span class="w-8 h-8 shrink-0 flex items-center justify-center rounded-[10px] bg-(--lc-acc)/15 text-(--lc-acc)">
            <Icon icon={target === "network" ? "material-symbols-light:cast-rounded" : "material-symbols-light:dns-outline-rounded"} width="20" />
        </span>
        <h2 class="flex-1 min-w-0 truncate text-[13px] font-bold">{$t("server.play_server")}</h2>
        <!-- Carte son du serveur, ou appareil du réseau (UPnP, AirPlay) -->
        {#if admin}
        <div class="flex p-0.5 rounded-[10px] bg-(--lc-survol) text-[11px] font-semibold" role="tablist">
            {#each [{ id: "local", label: $t("ui.carte_son") }, { id: "network", label: $t("network_player.pill_network") }] as o (o.id)}
                <button type="button" role="tab" aria-selected={target === o.id}
                        class="px-2.5 h-6.5 rounded-lg cursor-pointer transition-colors {target === o.id ? 'bg-(--lc-menu) text-(--lc-tx) shadow-sm' : 'text-(--lc-mu) hover:text-(--lc-tx)'}"
                        onclick={() => serverPanel.set(o.id as "local" | "network")}>{o.label}</button>
            {/each}
        </div>
        {/if}
        <button type="button" aria-label={$t("common.close")} title={$t("common.close")}
                class="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer text-(--lc-mu) hover:text-(--lc-tx) hover:bg-(--lc-survol)"
                onclick={() => serverPanel.set(null)}>
            <Icon icon="material-symbols-light:close-rounded" width="18" />
        </button>
    </header>

    {#if target === "network"}
        <NetworkPlayerSection />
    {:else}
        <div class="p-4 flex flex-col gap-3">
            <div class="flex items-center gap-3">
                <span class="lecteur-pochette w-14 h-14 shrink-0 rounded-lg overflow-hidden">
                    {#if radio}
                        <span class="w-full h-full flex items-center justify-center bg-(--lc-survol) text-(--lc-mu)">
                            {#if radio.logo}<img src="/api/radios/logo?url={encodeURIComponent(radio.logo)}" alt="" class="w-full h-full object-cover" />
                            {:else}<Icon icon="material-symbols-light:radio-outline" width="28" />{/if}
                        </span>
                    {:else}
                        <CoverImg path={current?.thumbnail_path} class="w-full h-full" />
                    {/if}
                </span>
                <div class="min-w-0 flex-1">
                    {#if radio}
                        <p class="text-sm font-bold truncate">{radio.station}</p>
                        <p class="text-xs text-(--lc-acc) truncate">{radio.title ?? ""}</p>
                    {:else}
                        <p class="text-sm font-bold truncate">{current?.title ?? (status?.path ? name(status.path) : $t("msg.rien_en_lecture"))}</p>
                        <p class="text-xs text-(--lc-acc) truncate">{current?.artist ?? ""}</p>
                    {/if}
                    {#if hw}
                        <p class="mt-1 flex flex-wrap gap-1 font-mono text-[10px]">
                            <span class="px-1.5 py-0.5 rounded-[5px] bg-(--lc-fmt-bg) text-(--lc-fmt-tx)" title={chaine ? `${chaine}\n${conteneur(hw)}` : conteneur(hw)}>{hw.valid_bits} bit · {(hw.sample_rate / 1000).toLocaleString()} kHz</span>
                            {#if chain?.dsd_to_pcm}<span class="px-1.5 py-0.5 rounded-[5px] bg-sky-500/14 text-sky-700 dark:text-sky-300" title={chaine}>{$t("pipeline.badge_dsd_pcm")}</span>
                            {:else if chain?.resampled_from}<span class="px-1.5 py-0.5 rounded-[5px] bg-sky-500/14 text-sky-700 dark:text-sky-300" title={chaine}>{$t("pipeline.badge_resampled")}</span>{/if}
                            {#if hw.dop}<span class="px-1.5 py-0.5 rounded-[5px] bg-violet-500/14 text-violet-700 dark:text-violet-300">DoP</span>{/if}
                            <span class="px-1.5 py-0.5 rounded-[5px] bg-(--lc-survol) text-(--lc-tx2)">{hw.exclusive ? $t("pipeline.badge_exclusive") : $t("pipeline.badge_shared")}</span>
                            {#if hw.bit_perfect}<span class="px-1.5 py-0.5 rounded-[5px] bg-emerald-500/14 text-emerald-700 dark:text-emerald-300">{$t("pipeline.badge_bit_perfect")}</span>{/if}
                            {#if status?.equalizer_active}<span class="px-1.5 py-0.5 rounded-[5px] bg-amber-500/14 text-amber-700 dark:text-amber-300">EQ</span>{/if}
                        </p>
                    {/if}
                </div>
            </div>

            {#if !radio}
            <div class="flex items-center gap-2 font-mono text-[10.5px] tabular-nums text-(--lc-mu)">
                <span class="min-w-8 text-right">{minutesSeconds(status?.position_seconds)}</span>
                <div class="group/progress flex-1 h-4 flex items-center cursor-pointer" role="slider" tabindex="-1" aria-label={$t("ui.position")}
                     aria-valuenow={Math.round(status?.position_seconds ?? 0)} onclick={seek} onkeydown={() => {}}>
                    <div class="relative w-full h-0.75 group-hover/progress:h-1.25 rounded-full bg-(--lc-rail) transition-[height]">
                        <div class="absolute inset-y-0 left-0 rounded-full bg-(--lc-acc)" style:width="{percent}%"></div>
                    </div>
                </div>
                <span class="min-w-8">{minutesSeconds(status?.duration_seconds)}</span>
            </div>
            {/if}

            <div class="flex items-center justify-center gap-1.5">
                <button type="button" aria-label={$t("player.stop")} title={$t("player.stop")} class={ib} onclick={() => command("/stop")}><Icon icon="material-symbols-light:stop-outline-rounded" width="22" /></button>
                <button type="button" aria-label={$t("player.prev")} title={$t("player.prev")} class={ib} onclick={() => command("/previous")}><Icon icon="material-symbols-light:skip-previous-rounded" width="28" /></button>
                <button type="button" aria-label={$t("ui.lecture_pause")} class="lecteur-lecture w-11 h-11 rounded-full flex items-center justify-center cursor-pointer bg-(--lc-play) text-(--lc-play-tx) transition-transform hover:scale-105 active:scale-95"
                        onclick={() => command("/toggle")}>
                    <Icon icon={status?.state === "Playing" ? "material-symbols-light:pause-rounded" : "material-symbols-light:play-arrow-rounded"} width="28" />
                </button>
                <button type="button" aria-label={$t("player.next")} title={$t("player.next")} class={ib} onclick={() => command("/next")}><Icon icon="material-symbols-light:skip-next-rounded" width="28" /></button>
                <input type="range" min="0" max="1" step="0.01" value={status?.volume ?? 1} aria-label={$t("common.volume")} class="w-20 accent-(--lc-acc)"
                       onchange={(e) => command("/volume", "PUT", { volume: Number(e.currentTarget.value) })} />
            </div>

            {#if error}<p class="text-xs text-red-500">{error}</p>{/if}
        </div>

        {#if snapshot.queue?.items.length}
            <div class="flex items-center justify-between px-4 pt-1 pb-1.5 text-[10.5px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">
                <span>{$t("ui.file_du_serveur")}</span>
                <button type="button" class="normal-case tracking-normal text-[11px] font-semibold hover:text-(--lc-tx) cursor-pointer" onclick={() => command("/queue", "DELETE")}>{$t("mini.clear_next")}</button>
            </div>
            <ul class="flex-1 overflow-y-auto scrollbar-app px-1.5 pb-2 text-[13px]">
                {#each snapshot.queue.items.filter((i) => !i.path.startsWith("rustmusic-radio:")) as item (item.id)}
                    {@const actif = item.id === snapshot.queue.current}
                    <li class="group flex items-center gap-2 px-2.5 py-1.5 rounded-[10px] {actif ? 'bg-(--lc-acc)/12 text-(--lc-acc) font-semibold' : 'hover:bg-(--lc-survol)'}">
                        <button type="button" class="flex-1 truncate text-left cursor-pointer" onclick={() => command(`/queue/${item.id}`)}>{name(item.path)}</button>
                        <button type="button" aria-label={$t("mini.remove")} title={$t("mini.remove")}
                                class="opacity-0 group-hover:opacity-100 focus-visible:opacity-100 text-(--lc-mu) hover:text-red-500 cursor-pointer"
                                onclick={() => command(`/queue/${item.id}`, "DELETE")}><Icon icon="material-symbols-light:close-rounded" width="16" /></button>
                    </li>
                {/each}
            </ul>
        {/if}
    {/if}
</div>
