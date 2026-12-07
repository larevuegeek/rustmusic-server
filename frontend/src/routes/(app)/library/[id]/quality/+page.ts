import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow } from "$lib/types/response/library";

// Qualité : les albums (avec leurs agrégats de qualité), rangés par niveau dans la page.
export const load: PageLoad = async ({ params, fetch }) => {
    const { result } = await sendJson<AlbumListRow[]>(`/api/libraries/${params.id}/albums`, "GET", undefined, fetch);
    return { albums: result?.data ?? [] };
};
