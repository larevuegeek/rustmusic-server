import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// Direction l'espace du compte, qui renvoie lui-même au login sans session.
// `parent()` d'abord : si le serveur n'est pas installé, la redirection du
// layout racine vers /install doit passer en premier.
export const load: PageLoad = async ({ parent }) => {
    await parent();

    redirect(307, "/account");
};
