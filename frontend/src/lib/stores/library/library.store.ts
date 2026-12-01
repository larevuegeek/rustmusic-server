import { writable } from "svelte/store";
import { invalidateAll } from "$app/navigation";

import { sendJson } from "$lib/api/json";
import type { LibraryTasks } from "$lib/types/response/library";

// État des tâches de bibliothèque (import, scan) du serveur. Les
// bibliothèques elles-mêmes viennent du layout (page.data.libraries).
export type LibraryState = {
    tasks: LibraryTasks | null,
    isImporting: boolean,
}

const initialState: LibraryState = {
    tasks: null,
    isImporting: false,
}

const libraryWriter = writable<LibraryState>(initialState);

let timer: ReturnType<typeof setTimeout> | null = null;

/** Interroge le serveur : vite pendant une tâche, rarement sinon. */
async function poll() {
    const { result } = await sendJson<LibraryTasks>("/api/libraries/tasks");
    const tasks = result?.data ?? null;
    let finished = false;

    libraryWriter.update((state) => {
        finished = state.isImporting && !tasks?.running;
        return { tasks, isImporting: tasks?.running ?? false };
    });

    // Une tâche vient de finir : les listes et compteurs changent
    if (finished) {
        await invalidateAll();
    }

    // Pochettes, portraits ou lot de tags en cours : suivis de près aussi
    // Vérification des artistes multiples aussi : son bilan s'affiche en direct (0.4).
    const check = tasks?.["artist-check-progress"];
    const busy = tasks?.running
        || [tasks?.["album-cover-progress"], tasks?.["artist-image-progress"]].some((p) => p && p.current < p.total)
        || (!!tasks?.["batch-progress"] && tasks?.["batch-done"]?.job_id !== tasks?.["batch-progress"]?.job_id)
        || (!!check && check.done < check.total);
    timer = setTimeout(poll, busy ? 1000 : 10000);
}

export const libraryStore = {
    subscribe: libraryWriter.subscribe,

    /** Démarre le suivi ; rend la fonction qui l'arrête. */
    watch(): () => void {
        if (timer === null) {
            poll();
        }
        return () => {
            if (timer !== null) clearTimeout(timer);
            timer = null;
        };
    },

    /** Relit les tâches tout de suite, sans supposer qu'un import commence (vérification lancée…). */
    poke() {
        if (timer === null) return;
        clearTimeout(timer);
        poll();
    },

    /** Une tâche vient d'être lancée : on suit tout de suite. */
    refresh() {
        if (timer !== null) clearTimeout(timer);
        libraryWriter.update((state) => ({ ...state, isImporting: true }));
        poll();
    },
};
