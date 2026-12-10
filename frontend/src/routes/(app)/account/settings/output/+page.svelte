<script lang="ts">
    // Audio (0.4) appliqué à la carte son du serveur : sortie, mode bit-perfect, qualité du
    // rééchantillonnage, mémoire tampon, Replay Gain et égaliseur. Le lecteur d'un onglet
    // décode dans le navigateur et n'a pas ces réglages : ils valent pour « Carte son du serveur ».
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";
    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
    import type { DeviceCapabilities, EqualizerSettings, LocalOutputSettings, ReplayGainMode } from "$lib/types/response/output";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import ChoiceTile from "$lib/components/ui/input/ChoiceTile.svelte";
    import RadioCheck from "$lib/components/ui/input/RadioCheck.svelte";
    import SegmentedPanel from "$lib/components/ui/input/SegmentedPanel.svelte";
    import TextField from "$lib/components/ui/input/TextField.svelte";
    import TogglePill from "$lib/components/ui/input/TogglePill.svelte";
    import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
    import SelectField from "$lib/components/ui/input/SelectField.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import Badge from "$lib/components/ui/text/Badge.svelte";

    let { data } = $props();

    const PRESET_LABELS: Record<string, string> = $derived({
        flat: $t("msg.neutre"), bass_boost: $t("server.eq_bass_boost"), bass_cut: $t("server.eq_bass_cut"), treble_boost: $t("server.eq_treble_boost"),
        treble_cut: $t("server.eq_treble_cut"), vocal: $t("msg.voix"), loudness: $t("msg.loudness"), rock: $t("msg.rock"), pop: "Pop",
        jazz: $t("msg.jazz"), classical: $t("msg.classique"), electronic: $t("msg.electronique"), acoustic: $t("msg.acoustique"),
    });
    const FILTRES: Record<string, string> = $derived({
        Peak: $t("msg.cloche"), LowShelf: $t("msg.plateau_bas"), HighShelf: $t("msg.plateau_haut"), LowPass: $t("server.eq_lowpass"),
        HighPass: $t("server.eq_highpass"), Notch: $t("server.eq_notch"), BandPass: $t("server.eq_bandpass"), AllPass: $t("server.eq_allpass"), Gain: $t("msg.gain"),
    });

    let settings = $state<LocalOutputSettings | null>(untrack(() => data.settings));
    let preset = $state<string | null>(null);
    let saving = $state(false);
    // Glissé du pré-ampli : affiché tout de suite, enregistré au relâché.
    let preampDraft = $state(untrack(() => data.settings?.replay_gain.preamp_db ?? 0));

    async function save(changes: Partial<LocalOutputSettings> = {}) {
        if (!settings) return;
        saving = true;
        const { result, error } = await sendJson<LocalOutputSettings>("/api/local/settings", "PUT", { ...settings, ...changes });
        saving = false;
        if (error || !result?.valid) {
            toasts.push({ type: "error", title: error ?? Object.values(result?.errors ?? {})[0] ?? $t("msg.enregistrement_impossible") });
            return;
        }
        if (result.data) {
            settings = result.data;
            preampDraft = result.data.replay_gain.preamp_db;
        }
    }

    // ─── Capacités de la sortie choisie : sondées sans rien jouer, à chaque changement de sortie ───
    const sortie = $derived(settings?.device_id ?? null);
    let capacites = $state<DeviceCapabilities | null | undefined>(undefined);
    $effect(() => {
        const device = sortie;
        let annule = false;
        capacites = undefined;
        const query = device === null ? "" : `?device=${encodeURIComponent(device)}`;
        void sendJson<DeviceCapabilities>(`/api/local/capabilities${query}`, "GET").then(({ result }) => {
            if (!annule) capacites = result?.data ?? null;
        });
        return () => (annule = true);
    });
    const khz = (hz: number) => (hz / 1000).toLocaleString();
    const capacitesVides = $derived(!capacites || (!capacites.exclusive_rates.length && !capacites.mix_rate));

    function choisirPreset(name: string | null) {
        preset = name;
        void save({ equalizer: name === null ? null : structuredClone(data.presets.find((p) => p.name === name)?.settings ?? null) });
    }

    // ─── Égaliseur : import d'un préréglage Equalizer APO / AutoEQ ───
    let apoText = $state("");
    let apoIgnored = $state<{ line: number; text: string; reason: string }[]>([]);
    let apoOuvert = $state(false);

    async function importApo() {
        const { result, error } = await sendJson<{ settings: EqualizerSettings; ignored: { line: number; text: string; reason: string }[] }>(
            "/api/local/equalizer/apo", "POST", { text: apoText },
        );
        if (error || !result?.data || !settings) {
            toasts.push({ type: "error", title: error ?? $t("msg.prereglage_illisible") });
            return;
        }
        apoIgnored = result.data.ignored;
        preset = null;
        await save({ equalizer: result.data.settings });
    }

    function setBand(i: number, gain: number) {
        if (!settings?.equalizer || !Number.isFinite(gain)) return;
        const equalizer = structuredClone($state.snapshot(settings.equalizer));
        equalizer.bands[i].gain_db = Math.max(-20, Math.min(20, gain));
        void save({ equalizer });
    }

    // ─── Échelles (code couleur de la 0.4) ───
    // Pause plus longue : la carte est rendue au système ; 0 : jamais.
    const delaisPause = $derived(
        [0, 5, 15, 30, 60, 300].map((s) => ({
            value: String(s),
            label: s === 0 ? $t("settings.output_release_never") : s < 60 ? `${s} s` : `${s / 60} min`,
        })),
    );

    const qualites = $derived([
        { value: "VeryHigh", label: $t("ui.tres_haute_qualite"), level: 4, tone: "green" as const },
        { value: "High", label: $t("ui.haute_qualite"), level: 3, tone: "amber" as const },
        { value: "Fast", label: $t("ui.rapide"), level: 2, tone: "sky" as const },
    ]);
    const modesReplayGain = $derived([
        { value: "Off", label: $t("settings.replay_gain_off"), icon: "material-symbols:do-not-disturb-on-outline-rounded" },
        { value: "Track", label: $t("settings.replay_gain_track"), icon: "material-symbols:music-note-rounded" },
        { value: "Album", label: $t("settings.replay_gain_album"), icon: "material-symbols:album-outline-rounded" },
        { value: "Smart", label: $t("settings.replay_gain_smart"), icon: "material-symbols:auto-awesome-outline-rounded" },
    ]);
    const rgMode = $derived((settings?.replay_gain.mode ?? "Off").toLowerCase());
</script>

<!-- Explication sous un choix. -->
{#snippet note(texte: string, conseil?: string)}
    <div class="flex items-start gap-3 px-5 pt-3.5 pb-4 text-sm leading-normal text-(--rg-tx2)">
        <Icon icon="material-symbols:info-outline-rounded" width="18" class="shrink-0 mt-0.5 text-(--rg-mu)" />
        <div class="min-w-0">
            {texte}
            {#if conseil}<small class="block text-[13px] text-(--rg-mu)">{conseil}</small>{/if}
        </div>
    </div>
{/snippet}

{#if !settings}
    <OptionGroup>
        <OptionBlock keywords="" class="px-5 py-4 text-[13px] text-(--rg-mu)">{$t("ui.reglages_indisponibles")}</OptionBlock>
    </OptionGroup>
{:else}
    <!-- ─── Sortie : la carte son de la machine du serveur ─── -->
    <OptionGroup foldKey="settings.output_group" title={$t("settings.output_group")} hint={$t("ui.la_carte_son_de_la_machine_qui_fait_tour")}>
        {#snippet action()}{#if saving}<Badge tone="neutral">{$t("server.settings_saving")}</Badge>{/if}{/snippet}
        {#each [{ id: null, name: $t("ui.peripherique_par_defaut_du_systeme"), is_default: false }, ...data.devices] as device (device.id ?? "")}
            {@const choisi = settings.device_id === device.id}
            <OptionItem title={device.name} desc={device.is_default ? $t("server.settings_system_default") : undefined} keywords="DAC carte son périphérique"
                        onclick={() => !choisi && save({ device_id: device.id })}>
                {#snippet lead()}
                    <span class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center {choisi ? 'bg-(--rg-gbg) text-(--rg-gtx)' : 'bg-(--rg-s2) text-(--rg-mu)'}">
                        <Icon icon={device.id === null ? "material-symbols:settings-suggest-outline-rounded" : "material-symbols:speaker-outline-rounded"} width="18" />
                    </span>
                {/snippet}
                <RadioCheck checked={choisi} />
            </OptionItem>
        {/each}
        <OptionBlock keywords="capacités fréquences résolution DoP DSD mixeur {$t('settings.output_caps_title')}" class="flex flex-col gap-2 px-5 py-4 text-[13px]">
            <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("settings.output_caps_title")}</p>
            {#if capacites === undefined}
                <p class="text-(--rg-mu)">{$t("settings.output_caps_loading")}</p>
            {:else if capacitesVides || !capacites}
                <p class="text-(--rg-mu)">{$t("settings.output_caps_none")}</p>
            {:else}
                <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5">
                    {#if capacites.exclusive_rates.length}
                        <dt class="text-(--rg-mu)">{$t("settings.output_caps_exclusive")}</dt>
                        <dd class="font-mono text-xs text-(--rg-tx)">
                            {capacites.exclusive_rates.map(khz).join(" · ")} kHz — {capacites.exclusive_bits.join(" · ")} bit{capacites.exclusive_float ? ` · ${$t("settings.output_caps_float")}` : ""}
                        </dd>
                    {/if}
                    {#if capacites.dop_rates.length}
                        <dt class="text-(--rg-mu)">{$t("settings.output_caps_dop")}</dt>
                        <dd class="font-mono text-xs text-(--rg-tx)">{capacites.dop_rates.map((r) => `DSD${Math.round(r / 44_100)}`).join(" · ")}</dd>
                    {/if}
                    {#if capacites.mix_rate}
                        <dt class="text-(--rg-mu)">{$t("settings.output_caps_mix")}</dt>
                        <dd class="font-mono text-xs text-(--rg-tx)">
                            {khz(capacites.mix_rate)} kHz{capacites.mix_bits ? ` · ${capacites.mix_bits} bit` : ""}{capacites.mix_channels ? ` · ${capacites.mix_channels} ch` : ""}
                        </dd>
                    {/if}
                </dl>
            {/if}
        </OptionBlock>
    </OptionGroup>

    <!-- ─── Mode de sortie ─── -->
    <OptionGroup foldKey="settings.output_mode" title={$t("settings.output_mode")} hint={$t("settings.output_mode_hint")}>
        <OptionBlock keywords="{$t('settings.output_mode')} {$t('settings.output_shared')} {$t('settings.output_exclusive')} bit-perfect" class="flex flex-col gap-4 p-4">
            <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-3" role="radiogroup" aria-label={$t("settings.output_mode")}>
                <ChoiceTile title={$t("settings.output_shared")} desc={$t("settings.output_shared_desc_linux")} selected={!settings.exclusive}
                            onclick={() => settings?.exclusive && save({ exclusive: false })} />
                <ChoiceTile title={$t("settings.output_exclusive")} desc={$t("ui.le_dac_recoit_le_fichier_sans_mixage_ni")} selected={settings.exclusive}
                            onclick={() => !settings?.exclusive && save({ exclusive: true })} />
            </div>
            <a href="/account/settings/guide" class="self-start flex items-center gap-1.5 px-1 text-[13px] font-semibold text-(--rg-gtx) hover:underline">
                <Icon icon="material-symbols:school-outline-rounded" width="17" />{$t("settings.output_mode_learn")}<span aria-hidden="true">→</span>
            </a>
            {#if settings.exclusive}
                <div class="flex gap-2.5 px-3.5 py-3 rounded-[10px] border text-[13px] leading-normal bg-(--rg-ambg) border-(--rg-ambd) text-(--rg-amtx)">
                    <Icon icon="material-symbols:warning-outline-rounded" width="18" class="shrink-0 text-(--rg-am)" />
                    <span>{$t("settings.output_exclusive_warning")}</span>
                </div>
            {/if}
        </OptionBlock>
        <OptionItem title={$t("settings.output_release")} desc={$t("settings.output_release_desc")} keywords="pause veille libérer rendre carte dac release">
            <SelectField value={String(settings.release_after_pause_s)} options={delaisPause} label={$t("settings.output_release")}
                         onchange={(v) => Number(v) !== settings?.release_after_pause_s && save({ release_after_pause_s: Number(v) })} />
        </OptionItem>
    </OptionGroup>

    <!-- ─── Qualité du rééchantillonnage (quand le DAC n'accepte pas la fréquence du fichier) ─── -->
    <OptionGroup foldKey="settings.audio_quality" title={$t("ui.reechantillonneur")} hint={$t("settings.audio_quality_hint")}>
        <OptionBlock keywords="{$t('ui.reechantillonneur')} {qualites.map((q) => q.label).join(' ')} cpu">
            <div class="px-4 pt-4">
                <SegmentedPanel value={settings.resampler_quality} options={qualites} label={$t("ui.reechantillonneur")} disabled={saving}
                                onchange={(v) => save({ resampler_quality: v as LocalOutputSettings["resampler_quality"] })} />
            </div>
            {@render note($t("server.settings_resampler_note"))}
        </OptionBlock>
    </OptionGroup>

    <!-- ─── Mémoire tampon : utile pour une musique sur un NAS ─── -->
    <OptionGroup foldKey="server.output_buffers" title={$t("server.settings_buffers")} hint={$t("ui.musique_sur_un_nas_l_avance_et_le_precha")}>
        <OptionItem title={$t("ui.tampon_materiel_ms_0_pilote")} desc={$t("server.settings_buffer_ms_desc")} keywords="tampon buffer latence ms">
            <TextField type="number" value={settings.buffer_ms} label={$t("ui.tampon_materiel_ms_0_pilote")} min={0} max={2000} mono class="w-24"
                       onchange={(v) => Number(v) !== settings?.buffer_ms && save({ buffer_ms: Math.max(0, Math.min(2000, Number(v) || 0)) })} />
        </OptionItem>
        <OptionItem title={$t("ui.avance_de_decodage_s")} desc={$t("server.settings_buffer_seconds_desc")} keywords="avance décodage secondes">
            <TextField type="number" value={settings.buffer_seconds} label={$t("ui.avance_de_decodage_s")} min={2} max={60} mono class="w-24"
                       onchange={(v) => Number(v) !== settings?.buffer_seconds && save({ buffer_seconds: Math.max(2, Math.min(60, Number(v) || 2)) })} />
        </OptionItem>
        <OptionItem title={$t("ui.prechargement_en_memoire_mo")} desc={$t("server.settings_preload_desc")} keywords="préchargement mémoire mo nas">
            <TextField type="number" value={settings.preload_mb} label={$t("ui.prechargement_en_memoire_mo")} min={0} max={4096} mono class="w-24"
                       onchange={(v) => Number(v) !== settings?.preload_mb && save({ preload_mb: Math.max(0, Math.min(4096, Number(v) || 0)) })} />
        </OptionItem>
    </OptionGroup>

    <!-- ─── Replay Gain ─── -->
    <OptionGroup foldKey="settings.replay_gain" title={$t("settings.replay_gain")} hint={$t("settings.replay_gain_hint")}>
        <OptionBlock keywords="{$t('settings.replay_gain')} {modesReplayGain.map((m) => m.label).join(' ')} volume">
            <div class="px-4 pt-4">
                <SegmentedPanel value={settings.replay_gain.mode} options={modesReplayGain} label={$t("settings.replay_gain")} disabled={saving}
                                onchange={(v) => settings && save({ replay_gain: { ...settings.replay_gain, mode: v as ReplayGainMode } })} />
            </div>
            {@render note(
                $t(`settings.replay_gain_${rgMode}_summary`).replace("{profile}", ""),
                rgMode === "off" ? undefined : `${$t(`settings.replay_gain_${rgMode}_advice`)} ${$t("settings.replay_gain_note")}`,
            )}
        </OptionBlock>
        {#if settings.replay_gain.mode !== "Off"}
            <OptionItem title={$t("settings.replay_gain_preamp")} desc={$t("settings.replay_gain_preamp_desc")} keywords="preamp gain db">
                <div class="w-56 max-sm:w-40 flex items-center gap-3">
                    <input type="range" min="-15" max="15" step="0.5" value={preampDraft} disabled={saving}
                           oninput={(e) => (preampDraft = Number(e.currentTarget.value))}
                           onchange={(e) => settings && save({ replay_gain: { ...settings.replay_gain, preamp_db: Number(e.currentTarget.value) } })}
                           class="flex-1 min-w-0 accent-(--rg-g) cursor-pointer disabled:cursor-wait" aria-label={$t("settings.replay_gain_preamp")} />
                    <span class="shrink-0 w-16 text-right font-mono text-xs tabular-nums text-(--rg-gtx)">
                        {preampDraft > 0 ? "+" : ""}{preampDraft.toFixed(1)} dB
                    </span>
                </div>
            </OptionItem>
            <OptionItem title={$t("ui.eviter_l_ecretage_d_apres_le_pic_du_fich")} keywords="écrêtage clipping pic"
                        onclick={() => settings && save({ replay_gain: { ...settings.replay_gain, prevent_clipping: !settings.replay_gain.prevent_clipping } })}>
                <ToggleSwitch checked={settings.replay_gain.prevent_clipping} label={$t("ui.eviter_l_ecretage_d_apres_le_pic_du_fich")}
                              onclick={() => settings && save({ replay_gain: { ...settings.replay_gain, prevent_clipping: !settings.replay_gain.prevent_clipping } })} />
            </OptionItem>
        {/if}
    </OptionGroup>

    <!-- ─── Égaliseur paramétrique (atténuation automatique contre l'écrêtage) ─── -->
    <OptionGroup foldKey="server.output_eq" title={$t("ui.egaliseur")} hint={$t("ui.parametrique_avec_attenuation_automatiqu")}>
        <OptionBlock keywords="{$t('ui.egaliseur')} {Object.values(PRESET_LABELS).join(' ')}" class="px-5 py-4">
            <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("server.settings_eq_presets")}</p>
            <div class="mt-3 flex flex-wrap gap-1.5">
                <TogglePill label={$t("settings.dmabuf_off")} checked={settings.equalizer === null} onclick={() => choisirPreset(null)} />
                {#each data.presets as p (p.name)}
                    <TogglePill label={PRESET_LABELS[p.name] ?? p.name} checked={settings.equalizer !== null && preset === p.name} onclick={() => choisirPreset(p.name)} />
                {/each}
            </div>
        </OptionBlock>

        {#if settings.equalizer}
            {#each settings.equalizer.bands as band, i (i)}
                <OptionItem title="{FILTRES[band.filter] ?? band.filter} · {band.frequency.toLocaleString()} Hz" desc="Q {band.q.toFixed(2)}" keywords="bande fréquence gain">
                    <div class="flex items-center gap-2">
                        <TextField type="number" value={band.gain_db} label="{$t('msg.gain')} {band.frequency} Hz" min={-20} max={20} mono class="w-20"
                                   onchange={(v) => Number(v) !== band.gain_db && setBand(i, Number(v))} />
                        <span class="text-xs text-(--rg-mu)">dB</span>
                    </div>
                </OptionItem>
            {/each}
            <OptionBlock keywords="pré-ampli" class="px-5 py-3 text-[13px] text-(--rg-mu)">
                {$t("server.settings_eq_preamp", { db: settings.equalizer.preamp_db.toFixed(1) })}{settings.equalizer.auto_preamp ? $t("msg.attenuation_automatique") : ""}
            </OptionBlock>
        {/if}

        <OptionItem title={$t("ui.importer_un_prereglage_equalizer_apo_aut")} desc={$t("server.settings_apo_desc")} keywords="apo autoeq import casque">
            <GhostButton icon={apoOuvert ? "material-symbols:expand-less-rounded" : "material-symbols:upload-file-outline-rounded"}
                         label={apoOuvert ? $t("common.close") : $t("settings.import_btn")} onclick={() => (apoOuvert = !apoOuvert)} />
        </OptionItem>
        {#if apoOuvert}
            <OptionBlock keywords="apo" class="flex flex-col gap-3 px-5 pb-4">
                <textarea bind:value={apoText} rows="6" placeholder={"Preamp: -6.2 dB\nFilter 1: ON PK Fc 105 Hz Gain 3.1 dB Q 0.70"}
                          class="rg-field w-full px-3 py-2 font-mono text-xs rounded-[10px] bg-(--rg-s2) border border-(--rg-off) text-(--rg-tx) outline-none resize-y"></textarea>
                <div class="flex justify-end">
                    <GhostButton icon="material-symbols:check-rounded" label={$t("settings.import_btn")} disabled={!apoText.trim()} busy={saving} onclick={importApo} />
                </div>
                {#if apoIgnored.length}
                    <ul class="text-xs text-(--rg-am)">
                        {#each apoIgnored as line (line.line)}<li>{$t("server.settings_apo_ignored", { line: line.line, reason: line.reason, text: line.text })}</li>{/each}
                    </ul>
                {/if}
            </OptionBlock>
        {/if}
    </OptionGroup>
{/if}
