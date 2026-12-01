import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { lastTab } from "$lib/config/libraryTabs";

// /library/{id} : la dernière section visitée de cette bibliothèque (0.4), sinon les morceaux.
// Le client seul rend les pages (ssr = false) : le stockage local est lisible ici.
export const load: PageLoad = ({ params }) => {
    redirect(307, `/library/${params.id}/${lastTab(Number(params.id))}`);
};
