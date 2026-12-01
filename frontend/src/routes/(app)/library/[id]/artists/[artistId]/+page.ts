import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, ArtistListRow, PaginatedTracks, TrackListRow } from "$lib/types/response/library";

/** Titres chargés d'un coup : la page les regroupe par album ; au-delà, « Afficher plus ». */
const ARTIST_TRACKS_PAGE = 500;

export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const artist = await sendJson<ArtistListRow>(`${base}/artists/${params.artistId}`, "GET", undefined, fetch);

    // Une absence n'est pas une panne : la page affiche son état d'erreur avec un lien de retour
    if (!artist.result?.data) {
        return { artist: null, albums: [] as AlbumListRow[], tracks: [] as TrackListRow[], totalTracks: 0, similar: [] as ArtistListRow[] };
    }

    // L'adresse peut porter l'id de bibliothèque de l'artiste : les listes veulent l'id d'artiste global
    const id = artist.result.data.id;
    const [albums, tracks, similar] = await Promise.all([
        sendJson<AlbumListRow[]>(`${base}/artist-albums/${id}`, "GET", undefined, fetch),
        sendJson<PaginatedTracks>(`${base}/artist-tracks/${id}?limit=${ARTIST_TRACKS_PAGE}`, "GET", undefined, fetch),
        sendJson<ArtistListRow[]>(`${base}/artist-similar/${id}?limit=12`, "GET", undefined, fetch),
    ]);

    return {
        artist: artist.result.data,
        albums: albums.result?.data ?? [],
        tracks: tracks.result?.data?.tracks ?? [],
        totalTracks: tracks.result?.data?.total ?? 0,
        similar: similar.result?.data ?? [],
    };
};
