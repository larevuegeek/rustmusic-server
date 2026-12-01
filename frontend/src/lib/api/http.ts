// Client HTTP de l'API (Karbon côté serveur).
//
// Ce que chaque appel doit faire, centralisées ici :
// - CSRF : Karbon pose un cookie `csrf_token` (lisible) sur les GET et exige
//   sa copie dans l'en-tête `X-CSRF-Token` sur les POST/PUT/PATCH/DELETE ;
// - profil : le profil d'écoute actif part dans l'en-tête `X-Profil-Id` ;
// - session : l'access token (cookie HttpOnly) dure 15 minutes. Une réponse
//   401 déclenche un renouvellement (POST /api/auth/refresh, cookie de
//   refresh) puis la requête est rejouée une fois.

import { get } from "svelte/store";
import { activeProfil } from "$lib/stores/profil/profil.store";

const SAFE_METHODS = ["GET", "HEAD", "OPTIONS"];

// Routes où un 401 est une réponse, pas une session expirée à renouveler.
const NO_REFRESH = [
    "/api/auth/login",
    "/api/auth/refresh",
    "/api/auth/logout",
    "/api/auth/password/",
    "/api/install/",
];

function csrfToken(): string {
    const match = document.cookie.match(/(?:^|;\s*)csrf_token=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : "";
}

function withCsrf(init: RequestInit): RequestInit {
    const method = (init.method ?? "GET").toUpperCase();
    const headers = new Headers(init.headers);

    // Le profil d'écoute actif de cet appareil (bibliothèques, playlists…)
    const profil = get(activeProfil);
    if (profil !== null && !headers.has("X-Profil-Id")) {
        headers.set("X-Profil-Id", String(profil));
    }

    if (!SAFE_METHODS.includes(method)) {
        const token = csrfToken();
        if (token) {
            headers.set("X-CSRF-Token", token);
        }
    }

    return { ...init, headers };
}

// Un seul renouvellement à la fois : plusieurs requêtes qui expirent ensemble
// attendent le même. Le refresh token tourne à chaque usage, deux
// renouvellements simultanés s'invalideraient l'un l'autre.
let refreshing: Promise<boolean> | null = null;

async function refreshSession(fetchFn: typeof fetch): Promise<boolean> {
    refreshing ??= fetchFn("/api/auth/refresh", withCsrf({ method: "POST" }))
        .then((res) => res.ok)
        .catch(() => false)
        .finally(() => {
            refreshing = null;
        });

    return refreshing;
}

/**
 * `fetch` vers l'API : en-tête CSRF ajouté, session renouvelée sur un 401.
 * Dans un `load`, passer le `fetch` de SvelteKit en troisième argument.
 */
export async function apiFetch(
    input: string,
    init: RequestInit = {},
    fetchFn: typeof fetch = fetch,
): Promise<Response> {
    const res = await fetchFn(input, withCsrf(init));

    if (res.status !== 401 || NO_REFRESH.some((prefix) => input.startsWith(prefix))) {
        return res;
    }

    if (!(await refreshSession(fetchFn))) {
        return res;
    }

    return fetchFn(input, withCsrf(init));
}
