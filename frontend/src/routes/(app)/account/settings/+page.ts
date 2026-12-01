import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// /account/settings n'a pas de page à lui : la première section, comme la 0.4.
export const load: PageLoad = () => {
    redirect(307, "/account/settings/general");
};
