import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { LibraryStats } from "$lib/types/response/library";

export const load: PageLoad = async ({ params, fetch, depends }) => {
    // Relues après chaque écoute comptée (player.store).
    depends("app:stats");
    const { result } = await sendJson<LibraryStats>(`/api/libraries/${params.id}/stats`, "GET", undefined, fetch);
    return { stats: result?.data ?? null };
};
