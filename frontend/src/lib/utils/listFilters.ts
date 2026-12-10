// Panneau Filtres des listes (Albums, Morceaux, Artistes, Années), sur le modèle de la page
// Genres : les filtres vivent dans l'adresse (ils survivent au retour et passent aux fiches),
// plusieurs choix d'une même section s'additionnent, les sections se cumulent.
import type { AlbumListRow, ArtistCombo, TrackCombo, TrackListRow } from "$lib/types/response/library";
import { trackQuality } from "$lib/utils/facets";
import { albumTier } from "$lib/utils/quality";
import { decadeOf } from "$lib/utils/period";
import { BEFORE, decadeKey, GENRE_TIERS, type GenreTier } from "$lib/utils/genreFilter";

/** Interrupteurs propres à certaines vues. */
export type Flag = "untagged" | "no_cover" | "favorites" | "no_portrait";
const FLAGS: Flag[] = ["untagged", "no_cover", "favorites", "no_portrait"];

/** Types d'album, dans l'ordre du panneau. */
export const ALBUM_TYPES = ["album", "single", "ep", "compilation"] as const;
export type AlbumType = (typeof ALBUM_TYPES)[number];

export type ListFilters = {
    /** Noms de genres, comparés sans la casse. */
    genres: string[];
    /** Décennies (1990…), 0 = avant 1960. */
    decades: number[];
    /** Une année précise, venue d'un lien (fiche d'un album ou d'un titre). */
    year: number | null;
    tiers: GenreTier[];
    formats: string[];
    /** Types d'album (Albums, Années). */
    types: AlbumType[];
    /** Taille minimale (Artistes : albums). */
    min: number;
    flags: Flag[];
};

/** Un filtre appliqué, en pastille retirable. */
export type Pill = { cle: string; label: string; retirer: () => void };

/** Libellé d'un drapeau en pastille. */
export const FLAG_LABEL: Record<Flag, string> = {
    untagged: "genres_view.untagged",
    no_cover: "filters.no_cover",
    favorites: "filters.favorites",
    no_portrait: "filters.no_portrait",
};

/**
 * Les pastilles des filtres appliqués ; `apply` reçoit les filtres sans celui qu'on retire.
 * `t` traduit, `decadeName` nomme une décennie, `minLabel` la taille (Artistes).
 */
export function listPills(
    f: ListFilters,
    apply: (f: ListFilters) => void,
    t: (k: string, v?: Record<string, string | number>) => string,
    decadeName: (d: number) => string,
    minLabel: (n: number) => string = (n) => String(n),
): Pill[] {
    return [
        ...(f.min > 1 ? [{ cle: "min", label: minLabel(f.min), retirer: () => apply({ ...f, min: 1 }) }] : []),
        ...f.genres.map((g) => ({ cle: `g${g}`, label: g, retirer: () => apply({ ...f, genres: f.genres.filter((x) => x !== g) }) })),
        ...f.decades.map((d) => ({ cle: `d${d}`, label: decadeName(d), retirer: () => apply({ ...f, decades: f.decades.filter((x) => x !== d) }) })),
        ...(f.year ? [{ cle: "year", label: String(f.year), retirer: () => apply({ ...f, year: null }) }] : []),
        ...f.tiers.map((q) => ({ cle: `q${q}`, label: t(`quality_view.tier_${q}`), retirer: () => apply({ ...f, tiers: f.tiers.filter((x) => x !== q) }) })),
        ...f.formats.map((x) => ({ cle: `f${x}`, label: x, retirer: () => apply({ ...f, formats: f.formats.filter((y) => y !== x) }) })),
        ...f.types.map((x) => ({ cle: `t${x}`, label: t(`album_view.type_${x}`), retirer: () => apply({ ...f, types: f.types.filter((y) => y !== x) }) })),
        ...f.flags.map((x) => ({ cle: `x${x}`, label: t(FLAG_LABEL[x]), retirer: () => apply({ ...f, flags: f.flags.filter((y) => y !== x) }) })),
    ];
}

export const NO_FILTERS: ListFilters = { genres: [], decades: [], year: null, tiers: [], formats: [], types: [], min: 1, flags: [] };

export const hasFlag = (f: ListFilters, flag: Flag) => f.flags.includes(flag);

/** Le nombre de filtres appliqués (badge du bouton). */
export const countFilters = (f: ListFilters) =>
    f.genres.length + f.decades.length + (f.year ? 1 : 0) + f.tiers.length + f.formats.length + f.types.length + (f.min > 1 ? 1 : 0) + f.flags.length;

export const toggleIn = <T>(list: T[], v: T) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

// ─── Adresse : ?genres=Rock,Jazz&decades=1960&tiers=cd&formats=FLAC&min=2&flags=no_cover ───
// Les genres sont séparés par « | » (un nom peut contenir une virgule).
const liste = (v: string | null, sep = ",") => (v ?? "").split(sep).map((x) => x.trim()).filter(Boolean);
const KEYS = ["genres", "decades", "year", "tiers", "formats", "types", "min", "flags"];
/** Anciennes adresses, encore données par des liens : `?genre=`, `?annee=`, `?quality=`, `?missing_cover=1`. */
const LEGACY = ["genre", "annee", "quality", "group", "missing_cover"];

export function readListFilters(p: URLSearchParams): ListFilters {
    const min = parseInt(p.get("min") ?? "", 10);
    const year = parseInt(p.get("year") ?? "", 10);
    const f: ListFilters = {
        genres: [...new Set(liste(p.get("genres"), "|"))],
        decades: [...new Set(liste(p.get("decades")).map(Number).filter((d) => Number.isInteger(d) && (d === BEFORE || (d >= 1900 && d % 10 === 0))))].sort((a, b) => a - b),
        year: year >= 1000 && year <= 9999 ? year : null,
        tiers: GENRE_TIERS.filter((t) => liste(p.get("tiers")).includes(t)),
        formats: [...new Set(liste(p.get("formats")).map((x) => x.toUpperCase()).filter((x) => /^[A-Z0-9]{1,12}$/.test(x)))],
        types: ALBUM_TYPES.filter((x) => liste(p.get("types")).includes(x)),
        min: min > 1 ? min : 1,
        flags: FLAGS.filter((x) => liste(p.get("flags")).includes(x)),
    };
    // Anciennes adresses (et l'ancien interrupteur « Compilations seulement »)
    if (liste(p.get("flags")).includes("compilations") && !f.types.includes("compilation")) f.types = [...f.types, "compilation"];
    const genre = p.get("genre");
    if (genre === "__sans__") f.flags = [...new Set([...f.flags, "untagged" as Flag])];
    else if (genre && !f.genres.length) f.genres = [genre];
    const annee = /^(\d{4})(s?)$/.exec(p.get("annee") ?? "");
    if (annee) {
        const y = Number(annee[1]);
        if (annee[2]) f.decades = [...new Set([...f.decades, decadeKey(decadeOf(y))])];
        else f.year ??= y;
    }
    const quality = p.get("quality") as GenreTier | null;
    if (quality && GENRE_TIERS.includes(quality) && !f.tiers.length) f.tiers = [quality];
    if (p.get("missing_cover") === "1") f.flags = [...new Set([...f.flags, "no_cover" as Flag])];
    return f;
}

/** Écrit les filtres dans `p`, efface ceux qui sont vides et (sauf `keepLegacy`) les anciennes
 *  clés : la page d'une période garde son `?annee=`. */
export function writeListFilters(p: URLSearchParams, f: ListFilters, keepLegacy = false): URLSearchParams {
    if (!keepLegacy) for (const k of LEGACY) p.delete(k);
    const set = (k: string, v: string) => (v ? p.set(k, v) : p.delete(k));
    set("genres", f.genres.join("|"));
    set("decades", f.decades.join(","));
    set("year", f.year ? String(f.year) : "");
    set("tiers", f.tiers.join(","));
    set("formats", f.formats.join(","));
    set("types", f.types.join(","));
    set("min", f.min > 1 ? String(f.min) : "");
    set("flags", f.flags.join(","));
    return p;
}

/** Les filtres seuls, en `?…` (vide sans filtre) : pour un lien vers une fiche ou un retour. */
export function filtersQuery(f: ListFilters): string {
    const q = writeListFilters(new URLSearchParams(), f).toString();
    return q ? `?${q}` : "";
}

/** Garde seulement les clés de filtres d'une adresse (pour comparer ou recopier). */
export const isFilterKey = (k: string) => KEYS.includes(k) || LEGACY.includes(k);

// ─── Tests ───

/** Décennie d'une année (clé du panneau), ou rien. */
export const decadeOfYear = (y: number | null | undefined) => (y && y >= 1900 ? decadeKey(Math.floor(y / 10) * 10) : null);

export function matchesGenres(genre: string | null | undefined, f: ListFilters): boolean {
    const g = genre?.trim().toLowerCase();
    if (hasFlag(f, "untagged") && g) return false;
    return !f.genres.length || (!!g && f.genres.some((x) => x.toLowerCase() === g));
}

export function matchesYear(year: number | null | undefined, f: ListFilters): boolean {
    if (f.year && year !== f.year) return false;
    const d = decadeOfYear(year);
    return !f.decades.length || (d != null && f.decades.includes(d));
}

/** Un album : genre, année, niveau (le plus faible de ses titres), formats, type, pochette. */
export function albumMatches(a: AlbumListRow, f: ListFilters): boolean {
    return (
        matchesGenres(a.genre, f) &&
        matchesYear(a.year, f) &&
        (!f.tiers.length || f.tiers.includes(albumTier(a).key as GenreTier)) &&
        (!f.formats.length || albumFormats(a).some((x) => f.formats.includes(x))) &&
        (!f.types.length || f.types.includes(a.album_type as AlbumType)) &&
        (!hasFlag(f, "no_cover") || !a.cover_url)
    );
}

/** Formats d'un album, en majuscules. */
export function albumFormats(a: AlbumListRow): string[] {
    return [...new Set((a.formats ?? "").split(",").map((x) => x.trim().toUpperCase()).filter(Boolean))];
}

/**
 * Un titre d'une fiche (période, artiste) : genre, année (celle de l'album, sinon la sienne),
 * niveau, format, compilation et pochette (de son album).
 */
export function trackMatches(x: TrackListRow, f: ListFilters, album: AlbumListRow | undefined): boolean {
    const tier = trackQuality(x);
    const format = (x.audio_format ?? "").toUpperCase();
    return (
        matchesGenres(x.genre, f) &&
        matchesYear(album?.year || parseInt(x.year ?? "", 10) || null, f) &&
        (!f.tiers.length || (tier !== "unknown" && f.tiers.includes(tier))) &&
        (!f.formats.length || (!!format && f.formats.includes(format))) &&
        (!f.types.length || (!!album && f.types.includes(album.album_type as AlbumType))) &&
        (!hasFlag(f, "no_cover") || !album?.cover_url)
    );
}

/** Une combinaison de titres de l'onglet Morceaux (genre, décennie, niveau, format, aimé, pochette). */
export function comboMatches(c: TrackCombo, f: ListFilters): boolean {
    return (
        matchesGenres(c.genre, f) &&
        (!f.decades.length || (c.decade != null && f.decades.includes(c.decade))) &&
        (!f.tiers.length || (!!c.tier && f.tiers.includes(c.tier))) &&
        (!f.formats.length || (!!c.format && f.formats.includes(c.format))) &&
        (!hasFlag(f, "favorites") || c.favorite) &&
        (!hasFlag(f, "no_cover") || c.no_cover)
    );
}

/** Crans du curseur « Masquer les petits artistes » (en albums), jusqu'au plus fourni. */
export const artistSizeSteps = (maxAlbums: number) => [1, 2, 3, 5, 10, 20, 50].filter((s) => s === 1 || s <= maxAlbums);

/** Les filtres qui portent sur les titres d'un artiste : ils demandent ses combinaisons. */
export const narrowsArtistTracks = (f: ListFilters) =>
    !!(f.genres.length || f.decades.length || f.tiers.length || f.formats.length || hasFlag(f, "untagged"));

/** Une combinaison de titres d'un artiste ; `genres` nomme l'index de genre. */
export function artistComboMatches(c: ArtistCombo, genres: string[], f: ListFilters): boolean {
    const [g, decade, tier, format] = c;
    return (
        matchesGenres(g == null ? null : genres[g], f) &&
        (!f.decades.length || (decade != null && f.decades.includes(decade))) &&
        (!f.tiers.length || (!!tier && f.tiers.includes(tier))) &&
        (!f.formats.length || (!!format && f.formats.includes(format)))
    );
}

/**
 * Un artiste (ou un compositeur) : sa taille en albums, son portrait et, si `combos` est
 * donné, au moins un de ses titres passe les filtres de titres. Sans `combos`, ces filtres
 * sont ignorés (compositeurs, combinaisons pas encore lues).
 */
export function artistMatches(
    a: { total_albums: number; thumbnail_path: string | null },
    f: ListFilters,
    combos?: { list: ArtistCombo[] | undefined; genres: string[] },
    ignoreMin = false,
): boolean {
    if (!ignoreMin && a.total_albums < f.min) return false;
    if (hasFlag(f, "no_portrait") && a.thumbnail_path) return false;
    if (!combos || !narrowsArtistTracks(f)) return true;
    return (combos.list ?? []).some((c) => artistComboMatches(c, combos.genres, f));
}

// ─── Comptes des choix du panneau ───

/** Combien d'éléments portent chaque clé ; `weight` compte un élément pour plusieurs (combinaisons). */
export function countKeys<T, K>(items: T[], keys: (x: T) => (K | null | undefined)[], weight: (x: T) => number = () => 1): Map<K, number> {
    const n = new Map<K, number>();
    for (const x of items) for (const k of new Set(keys(x))) if (k != null) n.set(k, (n.get(k) ?? 0) + weight(x));
    return n;
}

/** Genres par nom (sans la casse : l'orthographe la plus fréquente), les plus fournis d'abord. */
export function genreCounts(genres: (string | null | undefined)[], weights?: number[]): { key: string; count: number }[] {
    const parCle = new Map<string, Map<string, number>>();
    for (const [i, raw] of genres.entries()) {
        const g = raw?.trim();
        if (!g) continue;
        const graphies = parCle.get(g.toLowerCase()) ?? new Map<string, number>();
        graphies.set(g, (graphies.get(g) ?? 0) + (weights?.[i] ?? 1));
        parCle.set(g.toLowerCase(), graphies);
    }
    return [...parCle.values()]
        .map((graphies) => {
            const [key] = [...graphies.entries()].sort((x, y) => y[1] - x[1] || (x[0] < y[0] ? -1 : 1))[0];
            return { key, count: [...graphies.values()].reduce((s, v) => s + v, 0) };
        })
        .sort((a, b) => b.count - a.count || a.key.localeCompare(b.key));
}

export const sortedDecades = (n: Map<number, number>) => [...n].map(([key, count]) => ({ key, count })).sort((a, b) => a.key - b.key);
export const sortedByCount = (n: Map<string, number>) =>
    [...n].map(([key, count]) => ({ key, count })).sort((a, b) => b.count - a.count || a.key.localeCompare(b.key));
export const tierRecord = (n: Map<string, number>) => Object.fromEntries(GENRE_TIERS.map((t) => [t, n.get(t) ?? 0])) as Record<GenreTier, number>;
