// Pochettes des collections de la barre latérale (playlists, likés, récents) :
// GET /api/libraries/sidebar/covers, relu quand les playlists changent.

import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";

type CollectionCovers = { key: string; covers: string[] };

const writer = writable<Record<string, string[]>>({});
let pending: Promise<void> | null = null;

export const couverturesPlaylists = {
    subscribe: writer.subscribe,
    /** Plusieurs demandes rapprochées n'en font qu'une. */
    refresh(): Promise<void> {
        pending ??= sendJson<CollectionCovers[]>("/api/libraries/sidebar/covers")
            .then(({ result }) => {
                if (result?.valid && result.data) writer.set(Object.fromEntries(result.data.map((c) => [c.key, c.covers])));
            })
            .finally(() => (pending = null));
        return pending;
    },
};
