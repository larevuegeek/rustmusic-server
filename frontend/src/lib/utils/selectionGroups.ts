import { sendJson } from "$lib/api/json";
import { selectionStore } from "$lib/stores/library/selection.store";
import type { PaginatedTracks, TrackListRow } from "$lib/types/response/library";

// Cocher un album, un artiste, un genre, un compositeur ou un dossier (repris de la 0.4,
// helper/tools/selectionGroups) : le groupe est développé en pistes au clic.

export type GroupKind = "album" | "artist" | "genre" | "composer" | "path" | "playlist";

/** Les pistes d'un groupe, par l'API du serveur. */
export async function groupTracks(kind: GroupKind, libraryId: number, id: string): Promise<TrackListRow[]> {
    const base = `/api/libraries/${libraryId}`;
    const q = encodeURIComponent(id);
    switch (kind) {
        case "album":
            return (await sendJson<TrackListRow[]>(`${base}/albums/${id}/tracks`)).result?.data ?? [];
        case "artist":
            return (await sendJson<PaginatedTracks>(`${base}/artist-tracks/${id}?limit=5000`)).result?.data?.tracks ?? [];
        case "genre":
            return (await sendJson<TrackListRow[]>(`${base}/genre-tracks?genre=${q}`)).result?.data ?? [];
        case "composer":
            return (await sendJson<TrackListRow[]>(`${base}/composer-tracks?name=${q}`)).result?.data ?? [];
        case "path":
            return (await sendJson<TrackListRow[]>(`${base}/folder-tracks?path=${q}`)).result?.data ?? [];
        case "playlist":
            return (await sendJson<TrackListRow[]>(`/api/playlists/${id}/tracks`)).result?.data ?? [];
    }
}

/** Clé stable d'un groupe : préfixée par la nature (un album et un artiste peuvent partager un id). */
export function groupKey(kind: GroupKind, libraryId: number, id: string): string {
    return `${kind}:${libraryId}:${id}`;
}

/** Coche ou décoche un groupe ; le décochage ne redemande rien. */
export async function toggleGroupSelection(kind: GroupKind, libraryId: number, id: string): Promise<void> {
    await toggleTracksGroup(groupKey(kind, libraryId, id), () => groupTracks(kind, libraryId, id));
}

/** Coche ou décoche un groupe dont l'appelant fournit les pistes. */
export async function toggleTracksGroup(cle: string, load: () => Promise<TrackListRow[]>): Promise<void> {
    if (selectionStore.hasGroup(cle)) {
        selectionStore.toggleGroup(cle, []);
        return;
    }
    const tracks = await load();
    selectionStore.toggleGroup(cle, tracks.map((t) => ({ id: t.id, track: t })));
}
