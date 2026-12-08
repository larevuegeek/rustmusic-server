import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, ArtistListRow, GenreMix, LibraryStats } from "$lib/types/response/library";

// La fiche d'un mix : de quoi retrouver sa définition (comme la page Mix : genres, albums
// pour les décennies, nombre de titres Hi-Res ; les mix créés viennent du layout), et les
// albums et artistes de la bibliothèque pour présenter ceux du tirage. Le tirage lui-même
// se fait dans la page, par le cache du jour partagé avec les cartes.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const [genres, albums, artists, stats] = await Promise.all([
        sendJson<GenreMix[]>(`${base}/mix-genres`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        sendJson<ArtistListRow[]>(`${base}/artists`, "GET", undefined, fetch),
        sendJson<LibraryStats>(`${base}/stats`, "GET", undefined, fetch),
    ]);

    return {
        // Déjà décodée par SvelteKit
        cle: params.cle,
        mixGenres: genres.result?.data ?? [],
        allAlbums: albums.result?.data ?? [],
        allArtists: artists.result?.data ?? [],
        hires: stats.result?.data?.quality_hires ?? 0,
    };
};
