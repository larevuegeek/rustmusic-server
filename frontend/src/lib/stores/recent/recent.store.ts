import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import type { RecentFile } from "$lib/types/response/playlist";

// L'historique d'écoute du profil (GET /api/playback/recent), du plus récent
// au plus ancien. Partagé par l'accueil (hero, « Récemment joués ») : effacer
// un morceau se voit partout d'un coup, comme dans la 0.4.

const writer = writable<RecentFile[]>([]);

let loading: Promise<void> | null = null;

/** Relit l'historique ; deux appels rapprochés n'en font qu'un. */
function refresh(fetchFn: typeof fetch = fetch): Promise<void> {
    loading ??= sendJson<RecentFile[]>("/api/playback/recent", "GET", undefined, fetchFn)
        .then(({ result }) => {
            if (result?.valid) writer.set(result.data ?? []);
        })
        .finally(() => (loading = null));
    return loading;
}

/** Vide l'historique : la liste disparaît tout de suite, le serveur suit. */
async function clear() {
    writer.set([]);
    await sendOrToast("/api/playback/recent", "DELETE");
}

/** Retire un morceau de l'historique (pas du disque). */
async function remove(path: string) {
    writer.update((all) => all.filter((r) => r.path !== path));
    await sendOrToast("/api/playback/recent/remove", "POST", { path });
}

export const recent = {
    subscribe: writer.subscribe,
    refresh,
    clear,
    remove,
};
