import { get } from "svelte/store";
import { errorText, lang, t } from "$lib/i18n/i18n";
// Appels JSON de l'API, enveloppe { valid, data, errors } comprise.
//
// Renvoie soit la réponse du serveur (`result`, valide ou non : les erreurs
// de validation vont sous les champs), soit un message d'erreur général
// (`error` : serveur injoignable, refus 4xx/5xx) à afficher tel quel.
//
// Les erreurs codées du serveur (`code` d'un refus, `codes` d'un formulaire)
// s'affichent dans la langue choisie ; un code inconnu laisse le message
// français du serveur, précédé d'un intitulé traduit hors du français.

import { apiFetch } from "$lib/api/http";
import type { HttpResponse } from "$lib/types/common/http-response";

export type JsonOutcome<T> =
    | { result: HttpResponse<T>; error: null }
    | { result: null; error: string };

// Statuts dont le corps Karbon `{ error, message }` porte un message à montrer.
// Un 500 garde un message générique : le détail technique reste dans le journal du serveur.
const EXPLAINED_STATUSES = [400, 404, 409, 503];

type ErrorBody = { code?: unknown; message?: unknown };

/** Le corps JSON d'une erreur, `null` s'il est vide ou n'est pas du JSON. */
async function errorBody(res: Response): Promise<ErrorBody | null> {
    try {
        const body: unknown = await res.json();
        return body !== null && typeof body === "object" ? (body as ErrorBody) : null;
    } catch {
        return null;
    }
}

/**
 * Le message d'un refus : traduit d'après son `code` ; sans code connu, le message
 * français du serveur, tel quel en français, et précédé d'un intitulé traduit dans
 * les autres langues (le détail aide à signaler le problème). `null` s'il n'y a rien à lire.
 */
function refusalMessage(status: number, body: ErrorBody | null): string | null {
    const translated = errorText(body?.code);
    if (translated) return translated;
    const message = typeof body?.message === "string" ? body.message.trim() : "";
    if (!message) return null;
    return get(lang) === "fr" ? message : `${errorText(`generic_${status}`)} (${message})`;
}

/** Les erreurs de champs dont le code est connu, remplacées par leur traduction. */
export function localizeErrors<T>(result: HttpResponse<T>): HttpResponse<T> {
    const codes = result?.codes;
    if (!codes || typeof codes !== "object" || !result.errors || typeof result.errors !== "object") return result;

    const errors = { ...result.errors };
    for (const [field, code] of Object.entries(codes)) {
        const translated = errorText(code);
        if (translated) errors[field] = translated;
    }
    return { ...result, errors };
}

export async function sendJson<T>(
    url: string,
    method: "GET" | "POST" | "PUT" | "DELETE" = "GET",
    body?: unknown,
    fetchFn: typeof fetch = fetch,
): Promise<JsonOutcome<T>> {
    try {
        const res = await apiFetch(
            url,
            {
                method,
                // Un FormData (envoi de fichier) part tel quel, avec sa frontière
                headers: body === undefined || body instanceof FormData ? undefined : { "Content-Type": "application/json" },
                body: body === undefined ? undefined : body instanceof FormData ? body : JSON.stringify(body),
            },
            fetchFn,
        );

        if (res.status === 403) {
            return { result: null, error: get(t)("msg.action_non_autorisee") };
        }

        if (!res.ok) {
            // Refus expliqué par le serveur (requête invalide, introuvable, conflit,
            // service indisponible) : son message, traduit s'il est codé, s'affiche.
            // Une panne du serveur (500 avec son corps JSON) : il a répondu, l'opération a échoué.
            const body = await errorBody(res);
            const explained = EXPLAINED_STATUSES.includes(res.status) ? refusalMessage(res.status, body) : null;
            const failed = res.status === 500 && body ? errorText("generic_500") : null;
            return { result: null, error: explained ?? failed ?? get(t)("msg.le_serveur_ne_repond_pas_reessayez_dans") };
        }

        return { result: localizeErrors((await res.json()) as HttpResponse<T>), error: null };
    } catch {
        return { result: null, error: get(t)("msg.impossible_de_contacter_le_serveur") };
    }
}
