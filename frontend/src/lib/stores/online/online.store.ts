// Fonctions en ligne ouvertes par l'administrateur (podcasts, radios), pour
// tout profil : une page désactivée sur le serveur le dit, au lieu d'afficher
// des erreurs d'annuaire.
//
// GET /api/online/features → { podcasts: bool, radios: bool }. Tant que le
// serveur ne la propose pas, la réponse manque : tout est supposé ouvert, et
// l'annuaire dira lui-même s'il ne répond pas.

import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";

export type OnlineFeatures = { podcasts: boolean; radios: boolean };

const writer = writable<OnlineFeatures>({ podcasts: true, radios: true });

let loading: Promise<void> | null = null;

export const onlineFeatures = {
    subscribe: writer.subscribe,

    /** Une seule question par session ; `force` après un changement des réglages. */
    load(force = false) {
        if (loading && !force) return loading;
        loading = sendJson<OnlineFeatures>("/api/online/features").then(({ result }) => {
            if (result?.valid && result.data) writer.set({ podcasts: !!result.data.podcasts, radios: !!result.data.radios });
        });
        return loading;
    },
};
