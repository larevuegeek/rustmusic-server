<script lang="ts">
    // Détail de la chaîne audio, du fichier du serveur au son de l'onglet, dans le style du menu Sortie
    // (repris de la 0.4). Le navigateur décode et le système mixe : pas de bit-perfect ici.
    import Icon from "@iconify/svelte";

    import { lang, t } from "$lib/i18n/i18n";
    import type { TrackListRow } from "$lib/types/response/library";
    import { CHAINE, dsdLabel, isDsd, isTranscoded, pipelineMode, readableRate } from "$lib/utils/audioChain";

    let { track }: { track: TrackListRow } = $props();

    const formatRate = (hz: number) => readableRate(hz, $lang);

    const CANAUX: Record<number, string> = { 3: "3.0", 4: "4.0", 5: "5.0", 6: "5.1", 7: "6.1", 8: "7.1" };
    function channelsLabel(n: number | null): string | undefined {
        if (!n) return undefined;
        if (n === 1) return $t("pipeline.channels_mono");
        if (n === 2) return $t("pipeline.channels_stereo");
        return CANAUX[n] ?? `${n} ch`;
    }

    const etat = $derived.by(() => {
        const m = pipelineMode(track);
        return m ? CHAINE[m] : null;
    });
    const dsd = $derived(isDsd(track.audio_format));
    const transcode = $derived(isTranscoded(track));

    type Etape = { icone: string; titre: string; valeur: string; detail?: string; mono?: boolean; ton?: string };
    const AMBRE = "bg-amber-500/14 text-amber-700 dark:text-amber-300";

    const etapes = $derived.by(() => {
        const format = dsd ? dsdLabel(track.sample_rate) : (track.audio_format ?? track.extension ?? "").toUpperCase();
        const e: Etape[] = [{
            icone: "material-symbols-light:audio-file-outline-rounded",
            titre: $t("pipeline.source"),
            valeur: [format, track.sample_rate ? formatRate(track.sample_rate) : null, dsd ? "1 bit" : track.bits_per_sample ? `${track.bits_per_sample} bit` : null]
                .filter(Boolean).join(" · "),
            detail: channelsLabel(track.channels),
            mono: true,
        }];
        if (dsd) {
            e.push({
                icone: "material-symbols-light:tune-rounded",
                titre: $t("pipeline.decoding"),
                valeur: "DSD → PCM",
                detail: $t("server.decoded_by_server"),
                mono: true,
                ton: AMBRE,
            });
        }
        e.push({
            icone: "material-symbols-light:swap-horiz-rounded",
            titre: $t("pipeline.transport"),
            valeur: transcode ? "FLAC" : format,
            detail: transcode ? $t("server.transport_flac") : $t("server.transport_direct"),
            mono: true,
            ton: transcode ? AMBRE : undefined,
        });
        e.push({
            icone: "material-symbols-light:computer-outline-rounded",
            titre: $t("pipeline.output"),
            valeur: $t("server.browser_output"),
            detail: [channelsLabel(track.channels), $t("server.browser_mixer")].filter(Boolean).join(" · "),
        });
        return e;
    });
</script>

<div class="w-80 p-1.5 rounded-[14px] border text-left bg-(--lc-menu) border-(--lc-menu-bd) shadow-[0_18px_40px_rgba(0,0,0,0.35)] text-(--lc-tx)">
    <div class="flex items-center justify-between gap-2 px-2.5 pt-1.5 pb-1.5">
        <p class="text-[11px] font-bold uppercase tracking-[0.08em] text-(--lc-mu)">{$t("player.audio_chain")}</p>
        {#if etat}
            <span class="h-5.5 px-2 flex items-center gap-1.5 rounded-full border text-[10.5px] font-semibold whitespace-nowrap {etat.teinte}">
                <span class="w-1.5 h-1.5 rounded-full bg-current"></span>{$t(etat.cle)}
            </span>
        {/if}
    </div>
    {#if etat}<p class="px-2.5 pb-2.5 text-[11.5px] leading-snug text-(--lc-mu)">{$t(etat.desc)}</p>{/if}

    <!-- Étapes reliées, du fichier au son de l'onglet. -->
    <ol class="px-2.5 pt-1">
        {#each etapes as e, i (e.titre)}
            <li class="relative flex gap-3 pb-3">
                {#if i < etapes.length - 1}<span class="absolute left-3.25 top-7.5 -bottom-0.5 w-px bg-(--lc-menu-bd)"></span>{/if}
                <span class="shrink-0 w-6.5 h-6.5 rounded-lg flex items-center justify-center {e.ton ?? 'bg-(--lc-survol) text-(--lc-tx2)'}">
                    <Icon icon={e.icone} width="17" />
                </span>
                <span class="min-w-0 flex-1 leading-[1.3]">
                    <span class="block text-[10px] font-bold uppercase tracking-[0.07em] text-(--lc-mu)">{e.titre}</span>
                    <span class="block truncate text-[12.5px] font-semibold {e.mono ? 'font-mono font-medium text-[12px]' : ''}" title={e.valeur}>{e.valeur}</span>
                    {#if e.detail}<span class="block text-[11px] text-(--lc-mu)">{e.detail}</span>{/if}
                </span>
            </li>
        {/each}
    </ol>
</div>
