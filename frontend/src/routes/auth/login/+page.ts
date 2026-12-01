import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";
import { apiFetch } from "$lib/api/http";

// Déjà connecté (session valide) : inutile de revoir le formulaire.
// `parent()` d'abord : serveur pas installé → le layout racine envoie vers /install.
export const load: PageLoad = async ({ fetch, parent }) => {
    await parent();

    // Une session encore renouvelable compte aussi (apiFetch renouvelle)
    const res = await apiFetch("/api/account/me", {}, fetch);

    if (res.ok) {
        redirect(307, "/account");
    }
};
