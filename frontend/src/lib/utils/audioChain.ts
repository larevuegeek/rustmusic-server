// Chaîne audio du lecteur du navigateur : du fichier du serveur au son de
// l'onglet. Pastilles et détail repris de la 0.4 (helper/audio/audioChain),
// ramenés à ce que le navigateur sait faire : il décode, le système mixe.

import type { TrackListRow } from "$lib/types/response/library";

/** Teintes des pastilles du lecteur, indépendantes de la pochette. */
export const TEINTE = {
    vert: "bg-emerald-500/12 border-emerald-600/25 text-emerald-800 dark:border-emerald-400/25 dark:text-emerald-300",
    violet: "bg-violet-500/12 border-violet-600/25 text-violet-800 dark:border-violet-400/30 dark:text-violet-300",
    ambre: "bg-amber-500/14 border-amber-600/30 text-amber-800 dark:border-amber-400/25 dark:text-amber-300",
    bleu: "bg-sky-500/12 border-sky-600/25 text-sky-800 dark:border-sky-400/25 dark:text-sky-300",
    neutre: "bg-(--lc-survol) border-(--lc-trait) text-(--lc-tx2)",
};

export type PipelineMode = "shared" | "transcoded" | "dsd";

/** État de la chaîne : neutre si le fichier arrive tel quel, ambre s'il est converti. */
export const CHAINE: Record<PipelineMode, { cle: string; desc: string; teinte: string; point: string }> = {
    shared: { cle: "pipeline.badge_shared", desc: "pipeline.shared_desc", teinte: TEINTE.neutre, point: "bg-(--lc-mu2)" },
    transcoded: { cle: "server.badge_transcoded", desc: "server.transcoded_desc", teinte: TEINTE.ambre, point: "bg-amber-500 dark:bg-amber-400" },
    dsd: { cle: "pipeline.badge_dsd_pcm", desc: "pipeline.dsd_pcm_desc", teinte: TEINTE.ambre, point: "bg-amber-500 dark:bg-amber-400" },
};

const DSD = ["DSF", "DFF", "SACD", "DSD"];
// Même règle que le serveur (karbon-audio, browser_playable) : sinon le flux arrive transcodé en FLAC
const NATIVE = ["flac", "wav", "wave", "mp3", "aac", "vorbis", "ogg", "opus"];

export const isDsd = (format: string | null | undefined) => DSD.includes((format ?? "").toUpperCase());

/** Le serveur transcode-t-il ce morceau pour le navigateur ? */
export function isTranscoded(track: Pick<TrackListRow, "audio_format" | "extension" | "bits_per_sample">): boolean {
    const format = (track.audio_format ?? track.extension ?? "").toLowerCase();
    return !NATIVE.includes(format) || (track.bits_per_sample ?? 0) > 24;
}

export function pipelineMode(track: TrackListRow | null): PipelineMode | null {
    if (!track) return null;
    if (isDsd(track.audio_format)) return "dsd";
    return isTranscoded(track) ? "transcoded" : "shared";
}

/** « 44,1 kHz », « 2,82 MHz », selon la langue. */
export function readableRate(hz: number, langue: string): string {
    const n = new Intl.NumberFormat(langue, { maximumFractionDigits: 2 });
    if (hz >= 1_000_000) return `${n.format(hz / 1_000_000)} MHz`;
    return hz >= 1_000 ? `${n.format(hz / 1_000)} kHz` : `${hz} Hz`;
}

/** « DSD64 », « DSD128 »… d'après la fréquence. */
export const dsdLabel = (rate: number | null | undefined) => (rate ? `DSD${Math.round(rate / 44100)}` : "DSD");

/** « 0:07 », « 1:02:05 » : position et durée du lecteur (0:00 plutôt qu'un tiret). */
export function minutesSeconds(seconds: number | null | undefined): string {
    const total = Math.max(0, Math.floor(seconds ?? 0));
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = String(total % 60).padStart(2, "0");
    return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}
