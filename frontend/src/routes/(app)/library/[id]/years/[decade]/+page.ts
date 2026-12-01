import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import { isDated, decadeOf } from "$lib/utils/period";
import type { AlbumListRow, ArtistListRow, TrackListRow } from "$lib/types/response/library";

// Une période : une décennie, ou l'une de ses années (`?annee=`). Ses titres viennent du
// serveur ; albums et artistes de la bibliothèque servent à en tirer ceux de la période.
export const load: PageLoad = async ({ params, url, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    // Une décennie illisible ou d'avant 1900 vaut 0 : la page affiche son erreur.
    const d = Number(params.decade);
    const decennie = isDated(d) ? decadeOf(d) : 0;
    const y = Number(url.searchParams.get("annee"));
    const annee = decennie && y >= decennie && y <= decennie + 9 ? y : null;

    if (!decennie) {
        return { decennie, annee, erreur: true, tracks: [] as TrackListRow[], allAlbums: [] as AlbumListRow[], allArtists: [] as ArtistListRow[] };
    }

    const [debut, fin] = annee != null ? [annee, annee] : [decennie, decennie + 9];
    const [tracks, albums, artists] = await Promise.all([
        sendJson<TrackListRow[]>(`${base}/year-tracks?start=${debut}&end=${fin}`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        sendJson<ArtistListRow[]>(`${base}/artists`, "GET", undefined, fetch),
    ]);

    return {
        decennie,
        annee,
        erreur: !tracks.result?.valid,
        tracks: tracks.result?.data ?? [],
        allAlbums: albums.result?.data ?? [],
        allArtists: artists.result?.data ?? [],
    };
};
