import { invalidateAll } from "$app/navigation";

import { libraryStore } from "$lib/stores/library/library.store";
import type { LibraryTasks } from "$lib/types/response/library";

// Mises à jour en direct des pages ouvertes (la 0.4 écoutait les événements du
// moteur) : pochettes et portraits trouvés au fil d'une recherche, fin d'un scan ou
// d'un import. On compare le dernier événement de chaque tâche du suivi du serveur
// (GET /api/libraries/tasks) ; à chaque nouveauté, les données des pages se relisent,
// au plus toutes les 5 s pendant une recherche, et une dernière fois à la fin.

const EVENEMENTS = ["album-cover-progress", "artist-image-progress", "rescan-complete", "import-complete"] as const;
const INTERVALLE_MS = 5000;

const signature = (tasks: LibraryTasks | null) => EVENEMENTS.map((e) => JSON.stringify(tasks?.[e] ?? null)).join("|");

/** Suit les tâches tant que la bibliothèque est affichée ; rend la fonction qui arrête. */
export function watchLibraryEvents(): () => void {
    let vu: string | null = null;
    let dernier = 0;
    let differe: ReturnType<typeof setTimeout> | null = null;

    const relire = () => {
        differe = null;
        dernier = Date.now();
        void invalidateAll();
    };

    const stop = libraryStore.subscribe(({ tasks }) => {
        if (!tasks) return;
        const sig = signature(tasks);
        // Premier état connu : rien de nouveau.
        if (vu === null || sig === vu) {
            vu = sig;
            return;
        }
        vu = sig;
        if (differe) return;
        const attente = Math.max(0, dernier + INTERVALLE_MS - Date.now());
        differe = setTimeout(relire, attente);
    });

    return () => {
        stop();
        if (differe) clearTimeout(differe);
    };
}
