import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow } from "$lib/types/response/library";

// Tous les albums de la bibliothèque : recherche, filtres et tri se font à
// l'écran (comme la 0.4), y compris « sans pochette » (`?missing_cover=1`).
export const load: PageLoad = async ({ params, fetch }) => {
    const { result } = await sendJson<AlbumListRow[]>(`/api/libraries/${params.id}/albums`, "GET", undefined, fetch);

    return { albums: result?.data ?? [] };
};
