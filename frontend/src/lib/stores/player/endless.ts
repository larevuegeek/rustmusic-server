import { get } from "svelte/store";

import { sendJson } from "#lib/api/json.ts";
import { versions } from "#lib/stores/library/versions.store.ts";
import type { TrackListRow } from "#lib/types/response/library.ts";

/** Titres ajoutés à la fois. */
const STEP = 20;
/** Derniers titres de la file que le serveur regarde. */
const SEEN = 500;

/** La suite d'une file qui se termine : des titres proches des derniers, pris dans les bibliothèques du profil. */
export async function moreLike(queue: TrackListRow[], libraryId: number | null): Promise<TrackListRow[]> {
    const { result } = await sendJson<TrackListRow[]>("/api/playback/more-like", "POST", {
        paths: queue.slice(-SEEN).map((track) => track.path),
        library_id: libraryId,
        limit: STEP,
    });
    return get(versions).shown(result?.data ?? []);
}
