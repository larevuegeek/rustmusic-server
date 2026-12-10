// Recherches récentes : les éléments réellement ouverts depuis la recherche (pas le texte
// tapé), du plus récent au plus ancien, gardés dans le réglage `search_history` du profil.
// Chaque entrée garde de quoi s'afficher et s'ouvrir seule (image, liens artiste, album,
// année) : un clic ne relance pas la recherche.

import type { SearchResult } from "$lib/types/response/library";

export type HistoryEntry = {
    /** Type du résultat : track, album, artist, composer, playlist. */
    type: string;
    id: string;
    title: string;
    subtitle?: string | null;
    image?: string | null;
    library?: number | null;
    /** Chemin du fichier d'un morceau. */
    path?: string | null;
    artist_id?: string | null;
    artist?: string | null;
    album_id?: string | null;
    album?: string | null;
    year?: number | null;
};

/** Nombres proposés dans Apparence ; 0 = historique désactivé. */
export const HISTORY_SIZES = [0, 5, 10, 20] as const;
/** Une valeur de réglage tient en 8 192 caractères (serveur) : on garde de la marge. */
const MAX_CHARS = 8000;

export function historySize(raw: string | undefined): number {
    const n = Number(raw);
    return (HISTORY_SIZES as readonly number[]).includes(n) ? n : 5;
}

/** Lecture tolérante : un réglage abîmé donne un historique vide, jamais une erreur. */
export function parseHistory(raw: string | undefined | null): HistoryEntry[] {
    try {
        const list = JSON.parse(raw || "[]");
        if (!Array.isArray(list)) return [];
        return list.filter((e): e is HistoryEntry => !!e && typeof e === "object" && typeof e.type === "string" && typeof e.id === "string" && typeof e.title === "string");
    } catch {
        return [];
    }
}

export const sameEntry = (a: HistoryEntry, b: HistoryEntry) => a.type === b.type && a.id === b.id && (a.library ?? null) === (b.library ?? null);

export function fromResult(r: SearchResult): HistoryEntry {
    const e: HistoryEntry = { type: r.result_type, id: r.id, title: r.title, subtitle: r.subtitle, image: r.thumbnail_path, library: r.library_id, path: r.path };
    if (r.artist_id) e.artist_id = r.artist_id;
    if (r.artist) e.artist = r.artist;
    if (r.album_id) e.album_id = r.album_id;
    if (r.album) e.album = r.album;
    if (r.year) e.year = r.year;
    // Les champs vides ne prennent pas de place dans le réglage.
    for (const k of Object.keys(e) as (keyof HistoryEntry)[]) if (e[k] == null || e[k] === "") delete e[k];
    return e;
}

/** L'élément passe en tête (sans doublon) ; au-delà de `size`, les plus anciens partent. */
export function remember(list: HistoryEntry[], entry: HistoryEntry, size: number): HistoryEntry[] {
    if (size <= 0) return [];
    return [entry, ...list.filter((e) => !sameEntry(e, entry))].slice(0, size);
}

export const forget = (list: HistoryEntry[], entry: HistoryEntry) => list.filter((e) => !sameEntry(e, entry));

/** En texte pour le réglage ; trop long, les plus anciens partent d'abord. */
export function serializeHistory(list: HistoryEntry[]): string {
    let kept = list;
    let text = JSON.stringify(kept);
    while (kept.length && text.length > MAX_CHARS) {
        kept = kept.slice(0, -1);
        text = JSON.stringify(kept);
    }
    return text;
}
