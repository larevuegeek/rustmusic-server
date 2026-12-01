import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { ArtistListRow, ComposerView } from "$lib/types/response/library";

// Artistes et compositeurs (tag `composer`) : deux rayons de la même vue, comme dans la 0.4.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const [artists, composers] = await Promise.all([
        sendJson<ArtistListRow[]>(`${base}/artists`, "GET", undefined, fetch),
        sendJson<ComposerView[]>(`${base}/composers`, "GET", undefined, fetch),
    ]);

    return { artists: artists.result?.data ?? [], composers: composers.result?.data ?? [] };
};
