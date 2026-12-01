import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";

export type Backups = { backups: { name: string; size: number; created_at: string }[]; pending_restore: boolean };

export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();
    if (me.user.role !== "admin") {
        redirect(307, "/account");
    }
    const { result } = await sendJson<Backups>("/api/admin/backups", "GET", undefined, fetch);
    return { listing: result?.data ?? { backups: [], pending_restore: false } };
};
