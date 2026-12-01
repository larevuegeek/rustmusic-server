import { get } from "svelte/store";
import { errorText, t } from "$lib/i18n/i18n";
// Appels JSON de l'API, enveloppe { valid, data, errors } comprise.
//
// Renvoie soit la réponse du serveur (`result`, valide ou non : les erreurs
// de validation vont sous les champs), soit un message d'erreur général
// (`error` : serveur injoignable, refus 4xx/5xx) à afficher tel quel.
//
// Les erreurs codées du serveur (`code` d'un refus, `codes` d'un formulaire)
// s'affichent dans la langue choisie ; un code inconnu laisse le message
// français du serveur.

import { apiFetch } from "$lib/api/http";
import type { HttpResponse } from "$lib/types/common/http-response";

export type JsonOutcome<T> =
    | { result: HttpResponse<T>; error: null }
    | { result: null; error: string };

// Statuts dont le corps Karbon `{ error, message }` porte un message à montrer.
// Un 500 garde un message générique : le texte local, plus parlant, le remplace.
const EXPLAINED_STATUSES = [400, 404, 409, 503];

/** Le message d'un corps d'erreur JSON (traduit d'après son `code`), `null` s'il manque ou n'est pas lisible. */
async function serverMessage(res: Response): Promise<string | null> {
    try {
        const body: unknown = await res.json();
        if (body !== null && typeof body === "object") {
            const translated = "code" in body ? errorText((body as { code: unknown }).code) : null;
            if (translated) return translated;
            if ("message" in body) {
                const message = (body as { message: unknown }).message;
                if (typeof message === "string" && message.trim() !== "") return message;
            }
        }
    } catch {
        // corps vide ou non JSON
    }
    return null;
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
            const explained = EXPLAINED_STATUSES.includes(res.status) ? await serverMessage(res) : null;
            return { result: null, error: explained ?? get(t)("msg.le_serveur_ne_repond_pas_reessayez_dans") };
        }

        return { result: localizeErrors((await res.json()) as HttpResponse<T>), error: null };
    } catch {
        return { result: null, error: get(t)("msg.impossible_de_contacter_le_serveur") };
    }
}
