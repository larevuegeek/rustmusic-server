import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumDetailRow, ArtistListRow, TrackArtistRow, TrackDetailRow, TrackListRow } from "$lib/types/response/library";

// Fiche d'un morceau (0.4) : le morceau, ses crédits, puis son album (titres et fiche)
// et son artiste. Un morceau introuvable rend `track: null` : la page l'annonce
// avec un lien de retour, comme la 0.4, plutôt qu'une page d'erreur.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const [track, credits] = await Promise.all([
        sendJson<TrackDetailRow>(`${base}/tracks/${params.trackId}`, "GET", undefined, fetch),
        sendJson<TrackArtistRow[]>(`${base}/tracks/${params.trackId}/artists`, "GET", undefined, fetch),
    ]);
    const detail = track.result?.data ?? null;
    if (!detail) {
        return { track: null, credits: [] as TrackArtistRow[], albumTracks: [] as TrackListRow[], album: null, artist: null };
    }

    const [albumTracks, album] = detail.album_id
        ? await Promise.all([
              sendJson<TrackListRow[]>(`${base}/albums/${detail.album_id}/tracks`, "GET", undefined, fetch),
              sendJson<AlbumDetailRow>(`${base}/albums/${detail.album_id}`, "GET", undefined, fetch),
          ])
        : [null, null];
    const pistes = albumTracks?.result?.data ?? [];

    // L'artiste de la carte : celui de la ligne d'album (id global), sinon le premier crédité.
    const artistId = pistes.find((p) => p.id === detail.id)?.artist_id ?? credits.result?.data?.[0]?.artist_id ?? null;
    const artist = artistId ? await sendJson<ArtistListRow>(`${base}/artists/${artistId}`, "GET", undefined, fetch) : null;

    return {
        track: detail,
        credits: credits.result?.data ?? [],
        albumTracks: pistes,
        album: album?.result?.data ?? null,
        artist: artist?.result?.data ?? null,
    };
};
