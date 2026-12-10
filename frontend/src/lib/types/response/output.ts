// Types de /api/local/* — miroirs du lecteur local de karbon-audio.

export type OutputDevice = { id: string; name: string; is_default: boolean };

export type EqBand = { filter: string; frequency: number; gain_db: number; q: number; channels: number[]; enabled: boolean };
export type EqualizerSettings = { preamp_db: number; auto_preamp: boolean; bands: EqBand[] };

/** `Smart` : gain de l'album quand on écoute un album en entier, sinon celui du morceau. */
export type ReplayGainMode = "Off" | "Track" | "Album" | "Smart";

/** Ce qu'une sortie accepte sans conversion (karbon-audio `DeviceCapabilities`). */
export type DeviceCapabilities = {
    exclusive_rates: number[];
    exclusive_bits: number[];
    exclusive_float: boolean;
    /** Débits DSD transmissibles en DoP (2 822 400 pour le DSD64). */
    dop_rates: number[];
    mix_rate: number | null;
    mix_bits: number | null;
    mix_channels: number | null;
};

export type LocalOutputSettings = {
    device_id: string | null;
    exclusive: boolean;
    buffer_ms: number;
    resampler_quality: "Fast" | "High" | "VeryHigh";
    replay_gain: { mode: ReplayGainMode; preamp_db: number; fallback_db: number; prevent_clipping: boolean };
    equalizer: EqualizerSettings | null;
    volume: number;
    buffer_seconds: number;
    preload_mb: number;
    /** Pause plus longue (s) : la carte est rendue ; 0 : jamais. */
    release_after_pause_s: number;
};

/** Conteneur d'un échantillon envoyé à la carte son (karbon-audio `HardwareSample`). */
export type HardwareSample = "S16Le" | "S24Packed" | "S24In32Low" | "S32Le" | "F32Le";

export type HardwareFormat = {
    sample_rate: number;
    channels: number;
    sample: HardwareSample;
    valid_bits: number;
    exclusive: boolean;
    bit_perfect: boolean;
    dop: boolean;
    /** Ce que le système fait derrière le lecteur, ou pourquoi il s'est replié. */
    note: string | null;
};

/** Format d'un flux (karbon-audio `AudioSpec`) ; `sample_rate` en bits par seconde pour le DSD. */
export type AudioSpec = { sample_rate: number; channels: number; format: { Int: { bits: number } } | "Float" | "Dsd" };

/** Traitements de la piste entendue, du fichier au format joué (karbon-audio `PlaybackChain`). */
export type PlaybackChain = {
    codec: string | null;
    decoded: AudioSpec;
    /** DSD converti en PCM à cette fréquence. */
    dsd_to_pcm: number | null;
    /** Multicanal réduit en stéréo. */
    downmixed: boolean;
    /** Canaux envoyés quand la sortie refuse ceux du fichier (mono dupliqué, HDMI). */
    expanded_to: number | null;
    /** Rééchantillonné depuis cette fréquence. */
    resampled_from: number | null;
    /** ReplayGain appliqué, en dB. */
    replay_gain_db: number | null;
};

export type LocalStatus = {
    state: "Idle" | "Playing" | "Paused";
    item: number | null;
    path: string | null;
    /** Format joué, après les conversions de `chain`. */
    source: AudioSpec | null;
    chain: PlaybackChain | null;
    hardware: HardwareFormat | null;
    position_seconds: number;
    duration_seconds: number | null;
    queued: number;
    /** Audio décodé d'avance, en secondes. */
    buffered_seconds: number;
    volume: number;
    equalizer_active: boolean;
    last_error: string | null;
};

export type LocalQueue = { items: { id: number; path: string }[]; current: number | null; repeat: string };

/** Station jouée par la carte son du serveur ; `title` : morceau annoncé par la station. */
export type LocalRadio = { station: string; stream_url: string; logo: string | null; title: string | null };

export type LocalSnapshot = { status: LocalStatus | null; queue: LocalQueue | null; radio?: LocalRadio | null };
