import { get, writable } from "svelte/store";
import { invalidateAll } from "$app/navigation";

import { sendJson } from "$lib/api/json";
import type { LibraryPin } from "$lib/types/response/library";

// Albums et artistes épinglés de la bibliothèque ouverte (repris de la 0.4, pins.store),
// lus et changés par /api/libraries/{id}/pins. La barre latérale relit les siens à
// chaque invalidation : un changement fait ici l'y met à jour aussi.

export type PinKind = "album" | "artist";

type PinsState = { libraryId: number | null; pins: LibraryPin[] };

const pinsWriter = writable<PinsState>({ libraryId: null, pins: [] });

let demande = 0;

async function load(libraryId: number | null) {
    const n = ++demande;
    if (libraryId == null) {
        pinsWriter.set({ libraryId: null, pins: [] });
        return;
    }
    const { result } = await sendJson<LibraryPin[]>(`/api/libraries/${libraryId}/pins`);
    // Une réponse doublée par un changement de bibliothèque est jetée.
    if (n === demande && result?.valid) pinsWriter.set({ libraryId, pins: result.data ?? [] });
}

export const pinsStore = {
    subscribe: pinsWriter.subscribe,
    load,

    /** Épingle ou retire ; `false` si le serveur a refusé. */
    async setPinned(kind: PinKind, libraryId: number, id: string, pinned: boolean): Promise<boolean> {
        const segment = kind === "album" ? "albums" : "artists";
        const { result } = await sendJson(`/api/libraries/${libraryId}/pins/${segment}/${id}`, pinned ? "POST" : "DELETE");
        if (get(pinsWriter).libraryId === libraryId) await load(libraryId);
        await invalidateAll();
        return !!result?.valid;
    },
};

export function isPinned(state: PinsState, kind: PinKind, id: string | null | undefined): boolean {
    return !!id && state.pins.some((p) => p.kind === kind && p.id === id);
}
