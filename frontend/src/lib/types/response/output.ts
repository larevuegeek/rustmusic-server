// Types de /api/local/* — miroirs du lecteur local de karbon-audio.

export type OutputDevice = { id: string; name: string; is_default: boolean };

export type EqBand = { filter: string; frequency: number; gain_db: number; q: number; channels: number[]; enabled: boolean };
export type EqualizerSettings = { preamp_db: number; auto_preamp: boolean; bands: EqBand[] };

export type LocalOutputSettings = {
    device_id: string | null;
    exclusive: boolean;
    buffer_ms: number;
    resampler_quality: "Fast" | "High" | "VeryHigh";
    replay_gain: { mode: "Off" | "Track" | "Album"; preamp_db: number; fallback_db: number; prevent_clipping: boolean };
    equalizer: EqualizerSettings | null;
    volume: number;
    buffer_seconds: number;
    preload_mb: number;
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

export type LocalStatus = {
    state: "Idle" | "Playing" | "Paused";
    item: number | null;
    path: string | null;
    hardware: HardwareFormat | null;
    position_seconds: number;
    duration_seconds: number | null;
    queued: number;
    volume: number;
    equalizer_active: boolean;
    last_error: string | null;
};

export type LocalQueue = { items: { id: number; path: string }[]; current: number | null; repeat: string };

export type LocalSnapshot = { status: LocalStatus | null; queue: LocalQueue | null };
