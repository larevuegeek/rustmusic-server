import { sendJson } from "$lib/api/json";
import type { TrackListRow, TrackLocation } from "$lib/types/response/library";

// Où mène un morceau connu par son chemin (historique, file) : sa bibliothèque,
// sa fiche, son artiste, son album. Repris de la 0.4 (helper/library/trackLocation),
// la commande `get_track_locations` passant par POST /api/libraries/locate.

// Un chemin hors bibliothèque vaut `null`, et on le retient aussi : sans ça on
// le redemanderait à chaque affichage.
const known = new Map<string, TrackLocation | null>();

export async function locate(paths: string[]): Promise<Map<string, TrackLocation | null>> {
    const missing = [...new Set(paths.filter((p) => p && !known.has(p)))];

    if (missing.length > 0) {
        const { result } = await sendJson<TrackLocation[]>("/api/libraries/locate", "POST", { paths: missing });
        // Serveur muet : on ne retient rien, la prochaine demande réessaiera
        if (result?.valid) {
            for (const place of result.data ?? []) known.set(place.path, place);
            for (const p of missing) if (!known.has(p)) known.set(p, null);
        }
    }

    return new Map(paths.map((p) => [p, known.get(p) ?? null]));
}

export async function locateOne(path: string): Promise<TrackLocation | null> {
    return path ? ((await locate([path])).get(path) ?? null) : null;
}

/** Après un scan : les identifiants d'hier ont pu changer. */
export function forgetLocations() {
    known.clear();
}

/** L'adresse de la fiche du morceau, ou `null` s'il n'est pas en bibliothèque. */
export function trackLink(place: TrackLocation | null): string | null {
    return place ? `/library/${place.library_id}/tracks/${place.library_track_id}` : null;
}

export function artistLink(place: TrackLocation | null): string | null {
    return place?.artist_id ? `/library/${place.library_id}/artists/${place.artist_id}` : null;
}

export function albumLink(place: TrackLocation | null): string | null {
    return place?.library_album_id ? `/library/${place.library_id}/albums/${place.library_album_id}` : null;
}

/** Les morceaux de l'album du morceau, ou `null` s'il n'est pas en bibliothèque. */
export async function albumOf(path: string): Promise<{ tracks: TrackListRow[]; libraryId: number } | null> {
    const place = await locateOne(path);
    if (!place?.library_album_id) return null;
    const { result } = await sendJson<TrackListRow[]>(`/api/libraries/${place.library_id}/albums/${place.library_album_id}/tracks`);
    const tracks = result?.data ?? [];
    return tracks.length ? { tracks, libraryId: place.library_id } : null;
}

/** Les fiches des morceaux d'une liste de chemins, dans l'ordre de la liste. */
export async function rowsForPaths(paths: string[]): Promise<TrackListRow[]> {
    if (paths.length === 0) return [];
    const { result } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths });
    const byPath = new Map((result?.data ?? []).map((t) => [t.path, t]));
    return paths.map((p) => byPath.get(p)).filter((t): t is TrackListRow => !!t);
}
