import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { apiFetch } from "$lib/api/http";
import { settingsStore } from "$lib/stores/settings/settings.store";

// Le mini-lecteur (fenêtre compacte de l'application installée) : session exigée.
export const load: PageLoad = async ({ fetch }) => {
    const res = await apiFetch("/api/account/me", {}, fetch);
    if (res.status === 401) {
        redirect(307, "/auth/login");
    }
    // Hors de l'habillage de l'application : les réglages du profil (sens de la bulle du volume, favoris…) se lisent ici.
    await settingsStore.load(fetch);
    return {};
};
