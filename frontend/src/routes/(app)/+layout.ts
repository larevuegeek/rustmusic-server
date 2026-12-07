import { redirect, error } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { LayoutLoad } from "./$types";

import { apiFetch } from "$lib/api/http";
import { sendJson } from "$lib/api/json";
import type { Library } from "$lib/types/response/library";
import type { Playlist } from "$lib/types/response/playlist";
import type { HttpResponse } from "$lib/types/common/http-response";
import type { MeData } from "$lib/types/response/account";
import { settingsStore } from "$lib/stores/settings/settings.store";

// Garde des pages account : pas de session valide → login.
// Le cookie HttpOnly part tout seul avec le fetch (même origine).
// Mot de passe provisoire (posé par un administrateur) : rien d'autre tant
// qu'il n'est pas changé.
const PASSWORD_PAGE = "/account/settings/account";

// Chargé une fois : l'adresse n'est pas suivie (`untrack`), une navigation ne refait pas
// ces requêtes. Les actions qui modifient ces données appellent `invalidateAll()`.
export const load: LayoutLoad = async ({ fetch, parent, url, untrack, depends }) => {
    // Relu pendant un import ou un scan : compteurs de la barre latérale et de l'accueil.
    depends("app:libraries");
    // Le layout racine d'abord : serveur pas installé → /install, pas /auth/login
    await parent();

    // apiFetch : access token expiré → renouvelé avec le cookie de refresh
    const res = await apiFetch("/api/account/me", {}, fetch);

    if (res.status === 401) {
        redirect(307, "/auth/login");
    }

    if (!res.ok) {
        error(503, get(t)("server.error_server_unavailable"));
    }

    const result: HttpResponse<MeData> = await res.json();

    if (!result.valid || !result.data) {
        error(503, get(t)("server.error_server_unavailable"));
    }

    // À l'ouverture ; ensuite, le layout de l'application garde la page (navigation interne).
    if (result.data.user.must_change_password && untrack(() => url.pathname) !== PASSWORD_PAGE) {
        redirect(307, PASSWORD_PAGE);
    }

    // Les bibliothèques du profil actif (sidebar, sélecteur) ; ses réglages
    // avant le premier affichage (barre repliée, sections masquées…)
    const [libraries, playlists] = await Promise.all([
        sendJson<Library[]>("/api/libraries", "GET", undefined, fetch),
        sendJson<Playlist[]>("/api/playlists", "GET", undefined, fetch),
        settingsStore.load(fetch),
    ]);

    return { me: result.data, libraries: libraries.result?.data ?? [], playlists: playlists.result?.data ?? [] };
};
