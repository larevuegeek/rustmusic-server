import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

// L'ampli est un appareil de la maison : réglé par un administrateur (le serveur refuse de toute façon).
export const load: PageLoad = async ({ parent }) => {
    const { me } = await parent();
    if (me.user.role !== "admin") {
        redirect(307, "/account/settings/general");
    }
};
