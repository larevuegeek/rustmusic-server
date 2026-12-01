import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// Le serveur DLNA est rangé dans « Réseau & DLNA », comme la 0.4.
export const load: PageLoad = () => {
    redirect(307, "/account/settings/network");
};
