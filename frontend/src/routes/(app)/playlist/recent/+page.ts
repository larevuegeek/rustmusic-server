import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { TrackListRow } from "$lib/types/response/library";
import type { RecentFile } from "$lib/types/response/playlist";

// L'historique ne garde que les chemins : on reprend les fiches, dans l'ordre.
export const load: PageLoad = async ({ fetch }) => {
    const recent = await sendJson<RecentFile[]>("/api/playback/recent", "GET", undefined, fetch);
    const files = recent.result?.data ?? [];

    const rows = files.length
        ? await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths: files.map((f) => f.path) }, fetch)
        : null;
    const byPath = new Map((rows?.result?.data ?? []).map((t) => [t.path, t]));

    return {
        tracks: files.map((f) => byPath.get(f.path)).filter((t): t is TrackListRow => !!t),
    };
};
