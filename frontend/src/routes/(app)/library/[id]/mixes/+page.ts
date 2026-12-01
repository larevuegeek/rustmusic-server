import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, GenreMix, LibraryStats } from "$lib/types/response/library";

// Ce qu'il faut pour composer les mix (0.4, page Mix) : les genres assez variés,
// les albums (décennies) et le nombre de titres Hi-Res. Les mix créés sont des
// playlists du profil, déjà chargées par le layout de l'application.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const [genres, albums, stats] = await Promise.all([
        sendJson<GenreMix[]>(`${base}/mix-genres`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        sendJson<LibraryStats>(`${base}/stats`, "GET", undefined, fetch),
    ]);

    return {
        mixGenres: genres.result?.data ?? [],
        albums: albums.result?.data ?? [],
        hires: stats.result?.data?.quality_hires ?? 0,
    };
};
