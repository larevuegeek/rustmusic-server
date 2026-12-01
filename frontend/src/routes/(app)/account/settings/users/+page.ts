import { error, redirect } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { UserAdminData } from "$lib/types/response/admin";

// Réservé aux administrateurs (le serveur refuse de toute façon : 403).
export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();

    if (me.user.role !== "admin") {
        redirect(307, "/account/settings/account");
    }

    const { result } = await sendJson<UserAdminData[]>("/api/admin/users", "GET", undefined, fetch);

    if (!result?.data) {
        error(503, get(t)("server.error_users_unavailable"));
    }

    return { users: result.data };
};
