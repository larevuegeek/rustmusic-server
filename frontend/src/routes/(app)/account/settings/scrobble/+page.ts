import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// Le suivi d'écoute (ListenBrainz, Last.fm) est rangé dans « Écoute en ligne », comme la 0.4.
export const load: PageLoad = () => {
    redirect(307, "/account/settings/online#scrobble");
};
