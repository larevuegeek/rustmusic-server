import { player } from "$lib/stores/player/player.store";
import { albumOf, rowsForPaths } from "$lib/utils/trackLocation";

// Lancer la lecture d'un morceau connu par son chemin (historique, accueil).
// Le lecteur du navigateur lit des fiches de bibliothèque : les chemins
// passent d'abord par POST /api/playback/tracks.

/** Joue `startPath` dans la file faite de `paths` ; `start` : reprise à cette seconde. */
export async function playPaths(paths: string[], startPath: string, start = 0, libraryId: number | null = null) {
    const rows = await rowsForPaths(paths.includes(startPath) ? paths : [startPath, ...paths]);
    const index = rows.findIndex((r) => r.path === startPath);
    if (index >= 0) player.playList(rows, index, libraryId, start);
}

/**
 * Joue un morceau dans son album quand il est en bibliothèque (`fromStart` :
 * l'album depuis le début), sinon dans la file de secours `fallback`.
 */
export async function playInAlbum(
    path: string,
    { fromStart = false, start = 0, fallback = [] }: { fromStart?: boolean; start?: number; fallback?: string[] } = {},
) {
    const album = await albumOf(path);
    const index = album ? (fromStart ? 0 : album.tracks.findIndex((t) => t.path === path)) : -1;

    if (album && index >= 0) {
        player.playList(album.tracks, index, album.libraryId, fromStart ? 0 : start);
        return;
    }

    await playPaths(fallback.length ? fallback : [path], path, start);
}
