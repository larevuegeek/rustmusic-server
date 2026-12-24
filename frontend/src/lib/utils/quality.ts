// Onglet Qualité : les albums rangés selon la qualité audio de leurs titres. Mêmes règles,
// libellés et couleurs que le client de bureau. Un album figure à chaque niveau où il a des
// titres, et n'y compte que ceux-là (6 DSD, 5 Hi-Res, 4 Qualité CD, 3 Haute qualité, 2 Standard).
import type { AlbumListRow, TrackListRow } from "$lib/types/response/library";

export type QualityTierKey = "dsd" | "hires" | "cd" | "high" | "standard" | "unknown";

export type QualityTier = {
    key: QualityTierKey;
    /** Rang SQL du niveau ; aucun pour Inconnue. */
    rank: number | null;
    /** Badge carré de la vue liste. */
    badge: string;
    /** Teinte OKLCH. */
    hue: number;
    /** Intensité de la teinte : Inconnue reste presque grise. */
    chroma: number;
};

/** Du meilleur au moins bon : l'ordre de la page. */
export const QUALITY_TIERS: QualityTier[] = [
    { key: "dsd", rank: 6, badge: "DSD", hue: 300, chroma: 1 },
    { key: "hires", rank: 5, badge: "HR", hue: 85, chroma: 1 },
    { key: "cd", rank: 4, badge: "CD", hue: 150, chroma: 1 },
    { key: "high", rank: 3, badge: "HQ", hue: 250, chroma: 1 },
    { key: "standard", rank: 2, badge: "STD", hue: 55, chroma: 1 },
    { key: "unknown", rank: null, badge: "?", hue: 230, chroma: 0.15 },
];

const PAR_CLE = new Map(QUALITY_TIERS.map((t) => [t.key, t]));
export const tierByKey = (key: string | null | undefined): QualityTier | null => (key ? (PAR_CLE.get(key as QualityTierKey) ?? null) : null);

/** Couleur d'accent des tuiles (trait, bord au survol). */
export const tierAccent = (t: QualityTier) => `oklch(0.7 ${+(0.17 * t.chroma).toFixed(4)} ${t.hue})`;
/** Point des pastilles. */
export const tierDot = (t: QualityTier) => `oklch(0.42 ${+(0.1 * t.chroma).toFixed(4)} ${t.hue})`;

/** Débits nominaux : un débit moyen se range sous le plus proche. */
const BITRATES = [320, 256, 192, 128, 96, 64];
const AC3_BITRATES = [640, 448, 384, ...BITRATES];
const FORMAT_BITRATES: Record<string, number[]> = { DTS: [1536, 1235, 768], AC3: AC3_BITRATES, EAC3: AC3_BITRATES };

/** Des titres d'un album de même niveau, format et groupe (24/96, DSD64, MP3 320…). */
export type AlbumQuality = {
    tier: QualityTierKey;
    /** Format en capitales, vide s'il est inconnu. */
    format: string;
    group: string;
    /** Rang de tri du groupe : les plus hauts d'abord. */
    order: number;
    tracks: number;
    /** Ce que le serveur attend pour ne donner que ces titres. */
    sounds: string[];
};

const UNKNOWN = QUALITY_TIERS[QUALITY_TIERS.length - 1];
const parRang = (rank: number) => QUALITY_TIERS.find((t) => t.rank === rank) ?? UNKNOWN;

/** Le groupe d'un titre : fréquence DSD, résolution, format, ou format et débit. */
export function qualityGroup(tier: QualityTierKey, format: string, bits: number, rate: number, kbps: number): { group: string; order: number } {
    switch (tier) {
        case "dsd":
            return { group: dsdLabel(rate), order: rate };
        case "hires":
            return { group: `${bits}/${khz(rate)}`, order: bits * 1_000_000 + rate };
        case "high":
        case "standard": {
            const nominal = nominalBitrate(kbps, format);
            return { group: `${format} ${nominal}`.trim(), order: nominal };
        }
        default:
            return { group: format, order: 0 };
    }
}

function readQualities(raw: string): AlbumQuality[] {
    // Un format avec perte n'a qu'un débit par album : la moyenne de ses titres.
    let parts: { tier: QualityTier; format: string; bits: number; rate: number; kbps: number; tracks: number; sound: string }[] = [];
    for (const line of raw.split(";").filter(Boolean)) {
        const [rank, format, bits, rate, kbps, tracks] = line.split("|");
        const tier = parRang(Number(rank));
        const lossy = tier.key === "high" || tier.key === "standard";
        const n = Number(tracks);
        const same = lossy ? parts.find((p) => p.tier === tier && p.format === format) : undefined;
        if (same) {
            same.kbps += Number(kbps) * n;
            same.tracks += n;
        } else {
            const sound = lossy ? `${rank}|${format}` : `${rank}|${format}|${bits}|${rate}`;
            parts.push({ tier, format, bits: Number(bits), rate: Number(rate), kbps: Number(kbps) * n, tracks: n, sound });
        }
    }
    // Un titre illisible ne range pas l'album parmi les inconnus.
    if (parts.some((p) => p.tier !== UNKNOWN)) parts = parts.filter((p) => p.tier !== UNKNOWN);
    const list: AlbumQuality[] = [];
    for (const p of parts) {
        const { group, order } = qualityGroup(p.tier.key, p.format, p.bits, p.rate, Math.round(p.kbps / Math.max(1, p.tracks)));
        const same = list.find((q) => q.tier === p.tier.key && q.format === p.format && q.group === group);
        if (same) {
            same.tracks += p.tracks;
            same.sounds.push(p.sound);
        } else {
            list.push({ tier: p.tier.key, format: p.format, group, order, tracks: p.tracks, sounds: [p.sound] });
        }
    }
    const place = (k: QualityTierKey) => QUALITY_TIERS.findIndex((t) => t.key === k);
    return list.sort((x, y) => place(x.tier) - place(y.tier) || y.order - x.order || x.group.localeCompare(y.group));
}

const lues = new WeakMap<AlbumListRow, AlbumQuality[]>();
/** Les qualités d'un album, de la meilleure à la moins bonne ; vide sans aucun titre. */
export function albumQualities(a: AlbumListRow): AlbumQuality[] {
    let list = lues.get(a);
    if (!list) lues.set(a, (list = readQualities(a.qualities ?? "")));
    return list;
}

/** Les niveaux d'un album ; Inconnue s'il n'a rien de connu. */
export function albumTiers(a: AlbumListRow): QualityTierKey[] {
    const tiers = [...new Set(albumQualities(a).map((q) => q.tier))];
    return tiers.length ? tiers : ["unknown"];
}

/** Ses titres sont de plusieurs niveaux. */
export const albumMixed = (a: AlbumListRow) => albumTiers(a).length > 1;

/** Formats connus, chacun une fois. */
export const albumFormats = (a: AlbumListRow) => [...new Set(albumQualities(a).map((q) => q.format).filter(Boolean))];

/** Des titres à l'un de ces niveaux et dans l'un de ces formats, les deux à la fois (vide : tous). */
export function hasSound(a: AlbumListRow, tiers: QualityTierKey[], formats: string[] = []): boolean {
    if (!tiers.length && !formats.length) return true;
    const list = albumQualities(a);
    if (!list.length) return !formats.length && tiers.includes("unknown");
    return list.some((q) => (!tiers.length || tiers.includes(q.tier)) && (!formats.length || formats.includes(q.format)));
}

/** « 44.1 », « 96 » : une fréquence en kHz, entière si elle tombe juste. */
export const khz = (rate: number) => (rate % 1000 === 0 ? String(rate / 1000) : (rate / 1000).toFixed(1));

/** DSD64, DSD128… : le multiple de 44,1 kHz (ou de 48 kHz) le plus proche, à moins de 4 kHz. */
export function dsdLabel(rate: number): string {
    for (const [base, suffix] of [[44_100, ""], [48_000, " (48k base)"]] as const) {
        const multiple = Math.round(rate / base);
        if ([64, 128, 256, 512, 1024].includes(multiple) && Math.abs(rate - multiple * base) < 4_000) return `DSD${multiple}${suffix}`;
    }
    return "DSD";
}

/** Le débit nominal le plus proche : un MP3 V0 à 245 kbit/s donne 256. */
export function nominalBitrate(avg: number, format = ""): number {
    return (FORMAT_BITRATES[format] ?? BITRATES).reduce((best, b) => (Math.abs(b - avg) < Math.abs(best - avg) ? b : best));
}

/** Un niveau, et éventuellement un de ses groupes. */
export type QualityPick = { tier: QualityTierKey; group: string | null };

const picked = (a: AlbumListRow, pick: QualityPick, noFormat: string) =>
    albumQualities(a).filter((q) => q.tier === pick.tier && (pick.group == null || (q.group || noFormat) === pick.group));

/** Titres de ces albums au niveau (ou dans le groupe) donné. */
export const tracksOf = (albums: AlbumListRow[], pick: QualityPick, noFormat: string) =>
    albums.reduce((s, a) => s + picked(a, pick, noFormat).reduce((n, q) => n + q.tracks, 0), 0);

/** Les qualités à demander au serveur pour n'avoir que ces titres. */
export const soundsOf = (albums: AlbumListRow[], pick: QualityPick, noFormat: string) => [
    ...new Set(albums.flatMap((a) => picked(a, pick, noFormat).flatMap((q) => q.sounds))),
];

export type QualityGroup = { label: string; rank: number; albums: AlbumListRow[] };
export type QualityLevel = { tier: QualityTier; albums: AlbumListRow[]; groups: QualityGroup[]; mixed: number };

/**
 * Les niveaux présents, du meilleur au moins bon ; dans chacun, les groupes par rang
 * décroissant, puis du plus fourni au moins fourni, puis par libellé.
 */
export function qualityLevels(albums: AlbumListRow[], noFormat: string): QualityLevel[] {
    return QUALITY_TIERS.map((tier) => {
        const liste = albums.filter((a) => hasSound(a, [tier.key]));
        const groupes = new Map<string, QualityGroup>();
        for (const a of liste) {
            for (const q of albumQualities(a).filter((q) => q.tier === tier.key)) {
                const label = q.group || noFormat;
                const g = groupes.get(label) ?? groupes.set(label, { label, rank: q.order, albums: [] }).get(label)!;
                // Deux formats d'un album peuvent donner le même groupe.
                if (g.albums[g.albums.length - 1] !== a) g.albums.push(a);
            }
        }
        const groups = [...groupes.values()].sort((x, y) => y.rank - x.rank || y.albums.length - x.albums.length || x.label.localeCompare(y.label));
        return { tier, albums: liste, groups, mixed: liste.filter(albumMixed).length };
    }).filter((n) => n.albums.length > 0);
}

/** Quatre pochettes : d'artistes différents d'abord, puis des albums les plus longs. */
export function mosaicCovers(albums: AlbumListRow[]): string[] {
    const avec = albums.filter((a) => a.cover_url).sort((x, y) => (y.total_duration ?? 0) - (x.total_duration ?? 0));
    const pris: AlbumListRow[] = [];
    const artistes = new Set<string>();
    for (const a of avec) {
        if (pris.length === 4) break;
        const artiste = a.artist_id ?? a.artist;
        if (artistes.has(artiste)) continue;
        artistes.add(artiste);
        pris.push(a);
    }
    for (const a of avec) {
        if (pris.length === 4) break;
        if (!pris.includes(a)) pris.push(a);
    }
    return pris.map((a) => a.cover_url!);
}

/** Les artistes les plus présents (en albums). */
export function topArtists(albums: AlbumListRow[], n = 3): string[] {
    const compte = new Map<string, number>();
    for (const a of albums) if (a.artist) compte.set(a.artist, (compte.get(a.artist) ?? 0) + 1);
    return [...compte.entries()].sort((x, y) => y[1] - x[1] || x[0].localeCompare(y[0])).slice(0, n).map(([nom]) => nom);
}

/**
 * Le niveau d'un morceau, avec les règles du serveur (`TRACK_QUALITY_RANK`) : DSD, Hi-Res
 * (sans perte au-delà de 16 bits ou 48 kHz), Qualité CD, puis le débit des formats avec perte.
 */
export function trackQuality(x: Pick<TrackListRow, "audio_format" | "bits_per_sample" | "sample_rate" | "bitrate">): QualityTierKey {
    const f = (x.audio_format ?? "").toUpperCase();
    if (x.bits_per_sample === 1 || f === "DSF" || f === "DFF") return "dsd";
    if (["FLAC", "ALAC", "WAV", "AIFF"].includes(f)) return (x.bits_per_sample ?? 0) > 16 || (x.sample_rate ?? 0) > 48000 ? "hires" : "cd";
    const debit = x.bitrate ?? 0;
    return debit >= 224 ? "high" : debit > 0 ? "standard" : "unknown";
}
