import { redirect, error } from "@sveltejs/kit";
import type { LayoutLoad } from "./$types";

import type { HttpResponse } from "$lib/types/common/http-response";
import type { MeData } from "$lib/types/response/account";

// Garde des pages account : pas de session valide → login.
// Le cookie HttpOnly part tout seul avec le fetch (même origine).
export const load: LayoutLoad = async ({ fetch }) => {
    const res = await fetch("/api/account/me");

    if (res.status === 401) {
        redirect(307, "/auth/login");
    }

    if (!res.ok) {
        error(503, "Serveur indisponible");
    }

    const result: HttpResponse<MeData> = await res.json();

    if (!result.valid || !result.data) {
        error(503, "Serveur indisponible");
    }

    return { me: result.data };
};
