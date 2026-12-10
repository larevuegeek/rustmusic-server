// Page Genres : recherche en liste (plusieurs genres choisis) et panneau Filtres (taille,
// décennies, qualité, formats). Décennies, niveaux et formats de chaque genre viennent du serveur.
import type { GenreView, TrackListRow } from "$lib/types/response/library";
import type { QualityTierKey } from "$lib/utils/quality";
import { trackQuality } from "$lib/utils/facets";

export type GenreTier = Exclude<QualityTierKey, "unknown">;
/** Du meilleur au moins bon, comme l'onglet Qualité. */
export const GENRE_TIERS: GenreTier[] = ["dsd", "hires", "cd", "high", "standard"];

export type GenreFilters = { min: number; decades: number[]; tiers: GenreTier[]; formats: string[] };
export const NO_GENRE_FILTERS: GenreFilters = { min: 1, decades: [], tiers: [], formats: [] };

/** Crans de « Masquer les petits genres » : nombre minimum de titres. */
export const SIZE_STEPS = [1, 5, 10, 25, 50, 100, 250, 500, 1000];
/** Les crans utiles : au-delà du genre le plus fourni, tout serait masqué. */
export const sizeSteps = (maxTracks: number) => SIZE_STEPS.filter((s) => s === 1 || s <= maxTracks);

/** Avant 1960 : une seule case, la liste resterait sinon trop longue. */
export const BEFORE = 0;
export const FIRST_DECADE = 1960;
export const decadeKey = (d: number) => (d < FIRST_DECADE ? BEFORE : d);

/** Décennies, niveaux ou formats choisis : ils resserrent les titres, pas seulement la liste. */
export const narrowsTracks = (f: Pick<GenreFilters, "decades" | "tiers" | "formats">) => !!(f.decades.length || f.tiers.length || f.formats.length);

/** Un titre passe-t-il chacun des filtres choisis ? (décennie, niveau, format) */
function keeps(f: GenreFilters, decade: number | null, tier: string | null, format: string | null): boolean {
    return (
        (!f.decades.length || (decade != null && f.decades.includes(decadeKey(decade)))) &&
        (!f.tiers.length || (tier != null && f.tiers.includes(tier as GenreTier))) &&
        (!f.formats.length || (format != null && f.formats.includes(format)))
    );
}

/** Les titres du genre que gardent décennies, niveaux et formats (comme le serveur). */
export function keptTracks(g: GenreView, f: GenreFilters): number {
    if (!narrowsTracks(f)) return g.total_tracks;
    return (g.combos ?? []).reduce((n, [d, t, x, tracks]) => n + (keeps(f, d, t, x) ? tracks : 0), 0);
}

/** Le genre reste s'il garde au moins `min` titres (et au moins un). */
export const matchesFilters = (g: GenreView, f: GenreFilters) => keptTracks(g, f) >= Math.max(1, f.min);

/** Même test pour un titre de la fiche d'un genre ; l'année est celle de l'album, sinon la sienne. */
export function trackKept(x: TrackListRow, f: GenreFilters, albumYear: number | null | undefined): boolean {
    const y = albumYear || parseInt(x.year ?? "", 10) || 0;
    const tier = trackQuality(x);
    return keeps(f, y >= 1900 ? Math.floor(y / 10) * 10 : null, tier === "unknown" ? null : tier, x.audio_format ? x.audio_format.toUpperCase() : null);
}

// ─── Dans l'adresse : ?decades=1960,1970&tiers=cd&formats=FLAC&min=50 ───
// La page Genres les garde au retour, et la fiche d'un genre reçoit ceux qui resserrent ses titres.
const liste = (v: string | null) => (v ?? "").split(",").map((x) => x.trim()).filter(Boolean);

export function readFilters(p: URLSearchParams): GenreFilters {
    const min = parseInt(p.get("min") ?? "", 10);
    return {
        min: min > 1 ? min : 1,
        decades: [...new Set(liste(p.get("decades")).map(Number).filter((d) => Number.isInteger(d) && (d === BEFORE || (d >= 1900 && d % 10 === 0))))].sort((a, b) => a - b),
        tiers: GENRE_TIERS.filter((t) => liste(p.get("tiers")).includes(t)),
        formats: [...new Set(liste(p.get("formats")).map((x) => x.toUpperCase()).filter((x) => /^[A-Z0-9]{1,12}$/.test(x)))],
    };
}

/** Écrit les filtres dans `p` (et efface ceux qui sont vides) ; `min` seulement si `withMin`. */
export function writeFilters(p: URLSearchParams, f: GenreFilters, withMin = true): URLSearchParams {
    const set = (k: string, v: string) => (v ? p.set(k, v) : p.delete(k));
    set("decades", f.decades.join(","));
    set("tiers", f.tiers.join(","));
    set("formats", f.formats.join(","));
    set("min", withMin && f.min > 1 ? String(f.min) : "");
    return p;
}

/** La requête de `GET /genres` filtrés, ou rien sans filtre de titres. */
export function genresQuery(f: GenreFilters): string {
    if (!narrowsTracks(f)) return "";
    const p = writeFilters(new URLSearchParams(), f, false);
    return `?${p.toString()}`;
}

export const activeFilters = (f: GenreFilters) => (f.min > 1 ? 1 : 0) + f.decades.length + f.tiers.length + f.formats.length;

/** Une clé → combien de genres la portent, d'après `keys(g)`. */
function countBy<K>(genres: GenreView[], keys: (g: GenreView) => K[]): Map<K, number> {
    const n = new Map<K, number>();
    for (const g of genres) for (const k of new Set(keys(g))) n.set(k, (n.get(k) ?? 0) + 1);
    return n;
}

/** Les décennies présentes, et combien de genres chacune compte. */
export function decadeColumns(genres: GenreView[]): { key: number; count: number }[] {
    return [...countBy(genres, (g) => (g.decades ?? []).map(decadeKey))].map(([key, count]) => ({ key, count })).sort((a, b) => a.key - b.key);
}

export function tierCounts(genres: GenreView[]): Record<GenreTier, number> {
    const n = countBy(genres, (g) => g.tiers ?? []);
    return Object.fromEntries(GENRE_TIERS.map((t) => [t, n.get(t) ?? 0])) as Record<GenreTier, number>;
}

/** Les formats présents, les plus répandus d'abord. */
export function formatCounts(genres: GenreView[]): { key: string; count: number }[] {
    return [...countBy(genres, (g) => g.formats ?? [])].map(([key, count]) => ({ key, count })).sort((a, b) => b.count - a.count || a.key.localeCompare(b.key));
}

// Minuscules sans accents, caractère par caractère : les positions restent celles du nom.
const fold = (s: string) => [...s].map((c) => c.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()[0] ?? c).join("");

/** Les genres dont le nom contient `q` (sans casse ni accents), les plus fournis d'abord. */
export function searchGenres(genres: GenreView[], q: string): GenreView[] {
    const f = fold(q.trim());
    return genres.filter((g) => !f || fold(g.name).includes(f)).sort((a, b) => b.total_tracks - a.total_tracks);
}

/** Le nom découpé autour de ce qui correspond à `q`, pour le surligner. */
export function highlight(name: string, q: string): { text: string; hit: boolean }[] {
    const f = fold(q.trim());
    const i = f ? fold(name).indexOf(f) : -1;
    if (i < 0) return [{ text: name, hit: false }];
    const chars = [...name];
    return [
        { text: chars.slice(0, i).join(""), hit: false },
        { text: chars.slice(i, i + f.length).join(""), hit: true },
        { text: chars.slice(i + f.length).join(""), hit: false },
    ].filter((p) => p.text);
}
