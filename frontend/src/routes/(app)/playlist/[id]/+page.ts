import { error } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { Group, Limit, Vocabulary } from "$lib/components/playlist/smart/types";
import type { TrackListRow } from "$lib/types/response/library";
import type { Playlist, PlaylistItem } from "$lib/types/response/playlist";

// Une playlist : sa fiche, ses morceaux et ses lignes (pour retirer un morceau).
// Une playlist auto apporte aussi ses règles, affichées en clair sous le titre.
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/playlists/${params.id}`;
    const [playlist, tracks, items] = await Promise.all([
        sendJson<Playlist>(base, "GET", undefined, fetch),
        sendJson<TrackListRow[]>(`${base}/tracks`, "GET", undefined, fetch),
        sendJson<PlaylistItem[]>(`${base}/items`, "GET", undefined, fetch),
    ]);

    if (!playlist.result?.data) {
        error(404, get(t)("server.error_playlist_not_found"));
    }

    let rules: { vocabulary: Vocabulary; group: Group & { limit?: Limit | null } } | null = null;
    if (playlist.result.data.is_smart) {
        const [voc, group] = await Promise.all([
            sendJson<Vocabulary>("/api/playlists/smart/vocabulary", "GET", undefined, fetch),
            sendJson<(Group & { limit?: Limit | null }) | null>(`/api/playlists/smart/${params.id}/rules`, "GET", undefined, fetch),
        ]);
        if (voc.result?.data && group.result?.data) rules = { vocabulary: voc.result.data, group: group.result.data };
    }

    return {
        playlist: playlist.result.data,
        tracks: tracks.result?.data ?? [],
        items: items.result?.data ?? [],
        rules,
    };
};
