import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";

export type ServerInfo = {
    name: string;
    version: string;
    data_dir: string | null;
    database_size: number;
    log_file: string;
    pending_restore: boolean;
    pending_reset: boolean;
};

export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();
    if (me.user.role !== "admin") {
        redirect(307, "/account");
    }
    const { result } = await sendJson<ServerInfo>("/api/admin/server", "GET", undefined, fetch);
    return { server: result?.data ?? null };
};
