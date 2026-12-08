// Filtres Genre / Année / Qualité, les mêmes partout (Albums, Morceaux, fiches) : les
// choix proposés et le test de chaque élément.
import { isDated, decadeOf } from "$lib/utils/period";
import { albumTier, QUALITY_TIERS, type QualityTierKey } from "$lib/utils/quality";
import type { AlbumListRow, TrackListRow } from "$lib/types/response/library";

/** Les axes de filtre ; une fiche ne propose pas le sien (pas de genre dans une fiche Genre). */
export type Facet = "genre" | "annee" | "qualite";

/** Albums sans genre, dans le menu Genre. */
export const NO_GENRE = "__sans__";

/** Un genre par nom, sans la casse (« Classical » = « classical ») : l'orthographe la plus fréquente, les plus fournis d'abord. */
export function genreChoices(items: { genre: string | null }[]): [string, number][] {
    const parCle = new Map<string, Map<string, number>>();
    for (const { genre } of items) {
        const g = genre?.trim();
        if (!g) continue;
        const graphies = parCle.get(g.toLowerCase()) ?? new Map<string, number>();
        graphies.set(g, (graphies.get(g) ?? 0) + 1);
        parCle.set(g.toLowerCase(), graphies);
    }
    return [...parCle.values()]
        .map((graphies) => {
            const [nom] = [...graphies.entries()].sort((x, y) => y[1] - x[1] || (x[0] < y[0] ? -1 : 1))[0];
            return [nom, [...graphies.values()].reduce((s, v) => s + v, 0)] as [string, number];
        })
        .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

export function matchesGenre(genre: string | null | undefined, pick: string | null): boolean {
    if (!pick) return true;
    if (pick === NO_GENRE) return !genre?.trim();
    return genre?.trim().toLowerCase() === pick.toLowerCase();
}

/** Choix du menu Année : « 1991 », ou une décennie « 1990s ». */
export type YearRange = { from: number; to: number; decade: boolean };

export function yearRange(pick: string | null | undefined): YearRange | null {
    const m = /^(\d{4})(s?)$/.exec(pick ?? "");
    if (!m) return null;
    const y = Number(m[1]);
    return m[2] ? { from: decadeOf(y), to: decadeOf(y) + 9, decade: true } : { from: y, to: y, decade: false };
}

export const decadePick = (d: number) => `${d}s`;

export function matchesYear(year: number | null | undefined, range: YearRange | null): boolean {
    return !range || (isDated(year) && year >= range.from && year <= range.to);
}

/** Année d'un morceau : « 1991-05-12 » donne 1991. */
export const trackYear = (x: { year: string | null }) => parseInt(x.year ?? "", 10) || null;

export type YearGroup = { decade: number; n: number; years: [number, number][] };

/** Les décennies, des plus récentes aux plus anciennes, chacune avec ses années. */
export function yearChoices(years: (number | null | undefined)[]): YearGroup[] {
    const parAnnee = new Map<number, number>();
    for (const y of years) if (isDated(y)) parAnnee.set(y, (parAnnee.get(y) ?? 0) + 1);
    const parDecennie = new Map<number, YearGroup>();
    for (const [y, n] of [...parAnnee.entries()].sort((a, b) => b[0] - a[0])) {
        const d = decadeOf(y);
        const g = parDecennie.get(d) ?? parDecennie.set(d, { decade: d, n: 0, years: [] }).get(d)!;
        g.n += n;
        g.years.push([y, n]);
    }
    return [...parDecennie.values()];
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

/** Les niveaux présents, du meilleur au moins bon. */
export function qualityChoices(keys: QualityTierKey[]): [QualityTierKey, number][] {
    const n = new Map<QualityTierKey, number>();
    for (const k of keys) n.set(k, (n.get(k) ?? 0) + 1);
    return QUALITY_TIERS.filter((t) => n.has(t.key)).map((t) => [t.key, n.get(t.key)!]);
}

/** Ce qu'une liste filtre : genre, choix d'année (`1991`, `1990s`), niveau. */
export type FacetPicks = { genre: string | null; annee: string | null; qualite: QualityTierKey | null };
export const NO_PICKS: FacetPicks = { genre: null, annee: null, qualite: null };
export const hasPicks = (p: FacetPicks) => !!(p.genre || p.annee || p.qualite);

export function albumMatches(a: AlbumListRow, p: FacetPicks): boolean {
    return matchesGenre(a.genre, p.genre) && matchesYear(a.year, yearRange(p.annee)) && (!p.qualite || albumTier(a).key === p.qualite);
}

export function trackMatches(x: TrackListRow, p: FacetPicks): boolean {
    return matchesGenre(x.genre, p.genre) && matchesYear(trackYear(x), yearRange(p.annee)) && (!p.qualite || trackQuality(x) === p.qualite);
}
