import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";

/** Un fichier du cache de conversion (`GET /api/admin/transcode-cache`). */
export type TranscodeCacheEntry = {
    key: string;
    track_id: string | null;
    source_path: string;
    format: "flac" | "wav" | "aac";
    bitrate: number | null;
    size: number;
    created_at: string;
    last_used_at: string;
    hits: number;
    title: string | null;
    artist: string | null;
    album: string | null;
};

export type TranscodeCache = {
    settings: {
        dir: string;
        default_dir: boolean;
        default_dir_path: string;
        max_bytes: number;
        default_max_bytes: number;
        max_parallel: number;
        default_max_parallel: number;
    };
    usage: { bytes: number; files: number; free_bytes: number | null; active_conversions: number };
    entries: { items: TranscodeCacheEntry[]; total: number; page: number; per_page: number };
};

export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();
    if (me.user.role !== "admin") {
        redirect(307, "/account");
    }
    const { result, error } = await sendJson<TranscodeCache>("/api/admin/transcode-cache", "GET", undefined, fetch);
    return { cache: result?.data ?? null, loadError: error };
};
