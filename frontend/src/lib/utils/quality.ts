// Onglet Qualité : les albums rangés selon la qualité audio de leurs fichiers. Mêmes
// règles, libellés et couleurs que le client de bureau : un album doit être classé de la
// même façon des deux côtés. Le serveur donne, par album, les rangs du morceau le plus
// faible et du meilleur (6 DSD, 5 Hi-Res, 4 Qualité CD, 3 Haute qualité, 2 Standard).
import type { AlbumListRow } from "$lib/types/response/library";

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
    { key: "dsd", rank: 6, badge: "DSD", hue: 85, chroma: 1 },
    { key: "hires", rank: 5, badge: "HR", hue: 300, chroma: 1 },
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

const LOSSLESS = ["FLAC", "ALAC", "WAV", "AIFF"];
/** Débits nominaux : un débit moyen se range sous le plus proche. */
const BITRATES = [320, 256, 192, 128, 96, 64];

/** Le niveau d'un album : celui de son morceau le plus faible ; Inconnue si aucun n'a de rang. */
export function albumTier(a: AlbumListRow): QualityTier {
    return QUALITY_TIERS.find((t) => t.rank != null && t.rank === a.quality_min) ?? QUALITY_TIERS[QUALITY_TIERS.length - 1];
}

/** Des morceaux sont d'un niveau supérieur à celui où l'album est rangé. */
export const albumMixed = (a: AlbumListRow) => a.quality_min != null && a.quality_max != null && a.quality_max > a.quality_min;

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
export function nominalBitrate(avg: number): number {
    return BITRATES.reduce((best, b) => (Math.abs(b - avg) < Math.abs(best - avg) ? b : best));
}

const formatsOf = (a: AlbumListRow) => (a.formats ?? "").split(",").map((f) => f.trim()).filter(Boolean);

/**
 * Le groupe d'un album dans son niveau et son rang de tri (les plus hauts d'abord) :
 * fréquence DSD, résolution, format, ou format et débit. `noFormat` : « Sans format ».
 */
export function albumGroup(a: AlbumListRow, tier: QualityTier, noFormat: string): { label: string; rank: number } {
    const formats = formatsOf(a);
    const lossless = (f: string) => LOSSLESS.includes(f);
    switch (tier.key) {
        case "dsd": {
            const rate = Math.max(0, a.min_sample_rate ?? 0);
            return { label: dsdLabel(rate), rank: rate };
        }
        case "hires": {
            const bits = a.min_bits ?? 0;
            const rate = a.min_sample_rate ?? 0;
            return { label: `${bits}/${khz(rate)}`, rank: bits * 1_000_000 + rate };
        }
        case "cd":
            return { label: formats.find(lossless) ?? "FLAC", rank: 0 };
        case "high":
        case "standard": {
            const format = formats.find((f) => !lossless(f)) ?? "MP3";
            const nominal = nominalBitrate(Math.round(a.lossy_bitrate ?? 0));
            return { label: `${format} ${nominal}`, rank: nominal };
        }
        default:
            return { label: formats[0] ?? noFormat, rank: 0 };
    }
}

/** Un niveau, et éventuellement un de ses groupes : ce que filtre la liste des Albums. */
export type QualityPick = { tier: QualityTierKey; group: string | null };

export function matchesPick(a: AlbumListRow, pick: QualityPick, noFormat: string): boolean {
    const tier = albumTier(a);
    return tier.key === pick.tier && (pick.group == null || albumGroup(a, tier, noFormat).label === pick.group);
}

/** « Hi-Res · 24/96 », ou le niveau seul. */
export const pickLabel = (tierName: string, group: string | null) => (group ? `${tierName} · ${group}` : tierName);

export type QualityGroup = { label: string; rank: number; albums: AlbumListRow[] };
export type QualityLevel = { tier: QualityTier; albums: AlbumListRow[]; groups: QualityGroup[]; mixed: number };

/**
 * Les niveaux présents, du meilleur au moins bon ; dans chacun, les groupes par rang
 * décroissant, puis du plus fourni au moins fourni, puis par libellé.
 */
export function qualityLevels(albums: AlbumListRow[], noFormat: string): QualityLevel[] {
    const par = new Map<QualityTierKey, AlbumListRow[]>();
    for (const a of albums) {
        const k = albumTier(a).key;
        (par.get(k) ?? par.set(k, []).get(k)!).push(a);
    }
    return QUALITY_TIERS.filter((t) => par.has(t.key)).map((tier) => {
        const liste = par.get(tier.key)!;
        const groupes = new Map<string, QualityGroup>();
        for (const a of liste) {
            const { label, rank } = albumGroup(a, tier, noFormat);
            const g = groupes.get(label) ?? groupes.set(label, { label, rank, albums: [] }).get(label)!;
            g.albums.push(a);
        }
        const groups = [...groupes.values()].sort((x, y) => y.rank - x.rank || y.albums.length - x.albums.length || x.label.localeCompare(y.label));
        return { tier, albums: liste, groups, mixed: liste.filter(albumMixed).length };
    });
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

/** Titres d'une liste d'albums. */
export const tracksOf = (albums: AlbumListRow[]) => albums.reduce((s, a) => s + (a.total_tracks ?? 0), 0);
