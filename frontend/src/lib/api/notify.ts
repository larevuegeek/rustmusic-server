// Écritures « silencieuses » (enregistrer, supprimer, épingler…) : l'interface
// n'a rien à en faire si tout va bien, mais un échec ne doit pas passer
// inaperçu. `sendOrToast` envoie, et montre l'erreur dans une notification.

import { get } from "svelte/store";

import { t } from "$lib/i18n/i18n";
import { sendJson, type JsonOutcome } from "$lib/api/json";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";

/** Le message d'un échec (erreur générale, sinon première erreur de validation) ; `null` si l'appel a réussi. */
export function failureOf<T>(outcome: JsonOutcome<T>): string | null {
    if (outcome.error !== null) return outcome.error;
    if (outcome.result.valid) return null;
    return Object.values(outcome.result.errors ?? {})[0] ?? get(t)("msg.operation_impossible");
}

/** Notification d'erreur pour un appel qui a échoué ; rend `true` si l'appel a réussi. */
export function toastFailure<T>(outcome: JsonOutcome<T>, title?: string): boolean {
    const message = failureOf(outcome);
    if (message === null) return true;
    toasts.push({ type: "error", title: title ?? get(t)("notify.error"), message });
    return false;
}

/**
 * `sendJson` dont l'échec (serveur injoignable, refus, validation) s'affiche
 * en notification. Rend la même issue que `sendJson`, pour qui veut la suite.
 */
export async function sendOrToast<T>(
    url: string,
    method: "POST" | "PUT" | "DELETE",
    body?: unknown,
    title?: string,
): Promise<JsonOutcome<T>> {
    const outcome = await sendJson<T>(url, method, body);
    toastFailure(outcome, title);
    return outcome;
}
