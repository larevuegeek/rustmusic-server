import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { DirEntry, LibraryDir } from "$lib/types/response/library";

// Les dossiers importés (racines du fil d'Ariane) et, avec `?path`, le contenu
// d'un dossier : le chemin vit dans l'adresse pour que « Précédent » remonte
// d'un niveau, là où la 0.4 le gardait en mémoire (le serveur refuse tout chemin
// hors des dossiers de la bibliothèque).
export const load: PageLoad = async ({ params, url, fetch }) => {
    const path = url.searchParams.get("path");
    const base = `/api/libraries/${params.id}`;

    const [dirs, entries] = await Promise.all([
        sendJson<LibraryDir[]>(`${base}/dirs`, "GET", undefined, fetch),
        path ? sendJson<DirEntry[]>(`${base}/folders?path=${encodeURIComponent(path)}`, "GET", undefined, fetch) : Promise.resolve(null),
    ]);

    return {
        path,
        dirs: dirs.result?.data ?? [],
        entries: entries?.result?.data ?? [],
        // Dossier refusé ou disparu : la page le dit plutôt que d'afficher un dossier vide
        unreadable: !!path && !entries?.result?.valid,
    };
};
