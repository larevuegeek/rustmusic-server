import { error } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { LoginHistoryData, SessionData } from "$lib/types/response/account";

export const load: PageLoad = async ({ fetch }) => {
    const [sessions, history] = await Promise.all([
        sendJson<SessionData[]>("/api/auth/sessions", "GET", undefined, fetch),
        sendJson<LoginHistoryData[]>("/api/auth/history", "GET", undefined, fetch),
    ]);

    if (!sessions.result?.data || !history.result?.data) {
        error(503, get(t)("server.error_devices_unavailable"));
    }

    return { sessions: sessions.result.data, history: history.result.data };
};
