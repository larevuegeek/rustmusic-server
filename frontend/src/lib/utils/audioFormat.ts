// Formats et paliers de qualité des pistes (repris de la 0.4, helper/tools/audioFormatTools) :
// mêmes critères que les filtres du serveur, pour qu'un badge dise ce que filtre la liste.
import { get } from "svelte/store";
import { t, lang } from "$lib/i18n/i18n";

/** Le DSD se range dans un conteneur DSF ou DFF. */
export function isDsdFormat(format: string | null | undefined): boolean {
    const f = (format ?? "").toUpperCase();
    return f === "DSF" || f === "DFF";
}

/** 2 822 400 Hz → DSD64, 5 644 800 Hz → DSD128… ; « DSD » pour une fréquence inhabituelle. */
export function dsdLabel(sampleRate: number | null | undefined): string {
    if (!sampleRate) return "DSD";
    const ratio = Math.round(sampleRate / 44100);
    return [64, 128, 256, 512, 1024].includes(ratio) ? `DSD${ratio}` : "DSD";
}

/** « Mono » / « Stéréo » / « 5.1 » / « 6 ch ». */
export function formatChannels(channels: number | null | undefined): string {
    if (channels === 1) return get(t)("units.mono");
    if (channels === 2) return get(t)("units.stereo");
    if (channels === 6) return "5.1";
    if (channels === 8) return "7.1";
    if (!channels) return "?";
    return `${channels} ch`;
}

/** « 320 kb/s » ; au-delà de 1000, « 5,6 Mb/s » (sans perte HD, DSD). */
export function formatBitrate(kbps: number | null | undefined): string {
    if (!kbps || kbps <= 0) return "—";
    const loc = get(lang);
    if (kbps >= 1000) {
        return `${(kbps / 1000).toLocaleString(loc, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} Mb/s`;
    }
    return `${Math.round(kbps).toLocaleString(loc)} kb/s`;
}

/** « 96 kHz », « 44,1 kHz » : une décimale pour distinguer 44,1 de 48. */
export function formatRate(hz: number | null | undefined): string | null {
    if (!hz) return null;
    return `${(hz / 1000).toLocaleString(get(lang), { maximumFractionDigits: 1, useGrouping: false })} kHz`;
}

/** Badge Hi-Res d'un album d'après sa meilleure piste : « 24/96 », « DSD64 » ; `null` en qualité CD. */
export function hiResLabel(bits: number | null | undefined, frequence: number | null | undefined): string | null {
    if (bits === 1) return dsdLabel(frequence);
    if (!bits || !frequence || (bits <= 16 && frequence <= 48000)) return null;
    return `${bits}/${Math.floor(frequence / 1000)}`;
}

export type PalierPiste = "hires" | "lossless" | "lossy";
const SANS_PERTE = new Set(["FLAC", "ALAC", "WAV", "AIFF", "AIF", "APE", "WV", "WAVPACK", "TTA", "DSF", "DFF"]);

/** Hi-Res au-delà de 16 bits ou 48 kHz (DSD compris), sinon sans perte selon le format. */
export function trackTier(format: string | null | undefined, bits: number | null | undefined, frequence: number | null | undefined): PalierPiste {
    if ((bits ?? 0) > 16 || (frequence ?? 0) > 48000) return "hires";
    return SANS_PERTE.has((format ?? "").toUpperCase()) ? "lossless" : "lossy";
}

const khz = (r: number) => (r % 1000 ? (r / 1000).toFixed(1).replace(".", ",") : String(r / 1000));

/** « FLAC 24/96 », « DSD64 », « MP3 » : le format et, sans perte, sa résolution. */
export function formatCourt(format: string | null | undefined, bits: number | null | undefined, frequence: number | null | undefined): string {
    const f = (format ?? "").toUpperCase();
    if (bits === 1 || f === "DSF" || f === "DFF") return dsdLabel(frequence);
    if (!bits || !frequence) return f;
    return `${f} ${bits}/${khz(frequence)}`;
}

type PisteQualite = { audio_format: string | null; extension?: string | null; bits_per_sample: number | null; sample_rate: number | null; bitrate: number | null };

/** La meilleure piste d'un ensemble (DSD, profondeur, fréquence, débit) : palier et « FLAC 24 bit / 96 kHz ». */
export function bestQuality(pistes: PisteQualite[]): { palier: PalierPiste; texte: string } | null {
    const rank = (x: PisteQualite) => (x.bits_per_sample === 1 ? 1e9 : (x.bits_per_sample ?? 0) * 1e6) + (x.sample_rate ?? 0) + (x.bitrate ?? 0) / 1e4;
    let m: PisteQualite | null = null;
    for (const x of pistes) if (!m || rank(x) > rank(m)) m = x;
    if (!m) return null;
    const f = (m.audio_format ?? m.extension ?? "").toUpperCase();
    const palier = trackTier(m.audio_format, m.bits_per_sample, m.sample_rate);
    if (m.bits_per_sample === 1 || f === "DSF" || f === "DFF") return { palier, texte: dsdLabel(m.sample_rate) };
    if (palier !== "lossy" && m.bits_per_sample && m.sample_rate) return { palier, texte: `${f} ${m.bits_per_sample} bit / ${khz(m.sample_rate)} kHz` };
    return { palier, texte: m.bitrate ? `${f} ${formatBitrate(m.bitrate)}` : f };
}

/** « 3:07 » : la durée d'une piste dans une liste. */
export function minutesSeconds(secondes: number | null | undefined): string {
    if (!secondes) return "";
    const s = Math.floor(secondes);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
