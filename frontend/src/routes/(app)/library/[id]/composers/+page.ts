import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// Dans la 0.4, les compositeurs sont un rayon de la vue Artistes : /composers y mène.
// L'ancienne adresse d'un compositeur (`?name=`) mène à sa page.
export const load: PageLoad = ({ params, url }) => {
    const name = url.searchParams.get("name");
    if (name) {
        redirect(307, `/library/${params.id}/composers/${encodeURIComponent(name)}`);
    }
    redirect(307, `/library/${params.id}/artists?mode=composers`);
};
