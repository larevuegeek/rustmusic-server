import { writable } from "svelte/store";
import { invalidate, invalidateAll } from "$app/navigation";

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
// Une tâche vient d'être lancée : le serveur met un instant à publier sa première
// progression, on l'attend en suivant de près (sinon elle n'apparaît qu'au relevé suivant, 10 s).
let rapideJusqua = 0;
// Pendant un import ou un scan, les compteurs (barre latérale, accueil) sont relus de temps en temps.
const COMPTEURS_MS = 5000;
let compteursLus = 0;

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
    } else if (tasks?.running && Date.now() - compteursLus >= COMPTEURS_MS && document.visibilityState === "visible") {
        compteursLus = Date.now();
        await invalidate("app:libraries");
    }

    // Pochettes, portraits ou lot de tags en cours : suivis de près aussi
    // Vérification des artistes multiples aussi : son bilan s'affiche en direct (0.4).
    const check = tasks?.["artist-check-progress"];
    const busy = tasks?.running
        || [tasks?.["album-cover-progress"], tasks?.["artist-image-progress"]].some((p) => p && p.current < p.total)
        || (!!tasks?.["batch-progress"] && tasks?.["batch-done"]?.job_id !== tasks?.["batch-progress"]?.job_id)
        || (!!check && check.done < check.total);
    timer = setTimeout(poll, busy || Date.now() < rapideJusqua ? 1000 : 10000);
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
        rapideJusqua = Date.now() + 8000;
        clearTimeout(timer);
        poll();
    },

    /** Une tâche vient d'être lancée : on suit tout de suite. */
    refresh() {
        if (timer !== null) clearTimeout(timer);
        rapideJusqua = Date.now() + 8000;
        libraryWriter.update((state) => ({ ...state, isImporting: true }));
        poll();
    },
};
