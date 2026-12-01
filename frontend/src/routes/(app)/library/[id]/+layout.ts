import { error } from "@sveltejs/kit";
import { get } from "svelte/store";
import { t } from "$lib/i18n/i18n";
import type { LayoutLoad } from "./$types";

// La bibliothèque de l'URL doit être une de celles du profil actif.
export const load: LayoutLoad = async ({ params, parent }) => {
    const { libraries } = await parent();
    const library = libraries.find((l) => l.id === Number(params.id));

    if (!library) {
        error(404, get(t)("server.error_library_not_found"));
    }

    return { library };
};
