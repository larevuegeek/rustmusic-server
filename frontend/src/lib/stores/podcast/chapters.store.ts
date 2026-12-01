// Chapitres de l'épisode en cours (GET /api/podcasts/episodes/{id}/chapters) :
// repères sur la barre du lecteur, chapitre en cours sous le titre, liste.

import { derived, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { player } from "$lib/stores/player/player.store";
import type { Chapter } from "$lib/types/response/online";

type ChaptersState = { episodeId: number | null; list: Chapter[]; open: boolean };

const writer = writable<ChaptersState>({ episodeId: null, list: [], open: false });

// L'épisode change : ses chapitres, une fois
const episodeId = derived(player, ($p) => ($p.media?.kind === "episode" ? ($p.media.episodeId ?? null) : null));
let current: number | null = null;
episodeId.subscribe((id) => {
    if (id === current) return;
    current = id;
    writer.set({ episodeId: id, list: [], open: false });
    if (id === null) return;
    sendJson<Chapter[]>(`/api/podcasts/episodes/${id}/chapters`).then(({ result }) => {
        if (current !== id) return;
        writer.update((s) => ({ ...s, list: [...(result?.data ?? [])].sort((a, b) => a.start - b.start) }));
    });
});

export const chapters = {
    subscribe: writer.subscribe,
    setOpen(open: boolean) {
        writer.update((s) => ({ ...s, open }));
    },
};

/** Le chapitre joué à `position` (secondes), -1 avant le premier. */
export function chapterAt(list: Chapter[], position: number): number {
    let i = -1;
    for (let k = 0; k < list.length; k++) {
        if (list[k].start <= position + 0.25) i = k;
        else break;
    }
    return i;
}
