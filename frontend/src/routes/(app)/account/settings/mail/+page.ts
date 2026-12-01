import { error, redirect } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { PageLoad } from "./$types";

import { apiFetch } from "$lib/api/http";
import type { HttpResponse } from "$lib/types/common/http-response";
import type { MailSettingsData } from "$lib/types/response/admin";

// Réservé aux administrateurs : le serveur refuse de toute façon (403),
// on évite juste d'afficher une page inutilisable.
export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();

    if (me.user.role !== "admin") {
        redirect(307, "/account");
    }

    const res = await apiFetch("/api/admin/settings/mail", {}, fetch);

    if (!res.ok) {
        error(res.status === 403 ? 403 : 503, get(t)("server.error_settings_unavailable"));
    }

    const result: HttpResponse<MailSettingsData> = await res.json();

    if (!result.valid || !result.data) {
        error(503, get(t)("server.error_settings_unavailable"));
    }

    return { settings: result.data };
};
