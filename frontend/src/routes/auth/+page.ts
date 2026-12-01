import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// /auth n'a pas de page à lui : direction le formulaire de connexion.
export const load: PageLoad = () => {
    redirect(307, "/auth/login");
};
