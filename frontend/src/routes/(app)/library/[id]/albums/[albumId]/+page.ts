import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumDetailRow, TrackListRow } from "$lib/types/response/library";

// L'album et ses titres ; ce qui l'entoure (autres albums, artistes voisins) se
// charge ensuite dans la page, pour ne pas retarder l'affichage.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const [album, tracks] = await Promise.all([
        sendJson<AlbumDetailRow>(`${base}/albums/${params.albumId}`, "GET", undefined, fetch),
        sendJson<TrackListRow[]>(`${base}/albums/${params.albumId}/tracks`, "GET", undefined, fetch),
    ]);

    // Album introuvable : la page affiche son état d'erreur et le lien de retour (0.4).
    return {
        album: album.result?.data ?? null,
        tracks: tracks.result?.data ?? [],
    };
};
