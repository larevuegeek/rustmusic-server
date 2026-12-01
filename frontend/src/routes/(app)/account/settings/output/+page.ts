import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { EqualizerSettings, LocalOutputSettings, OutputDevice } from "$lib/types/response/output";

export const load: PageLoad = async ({ fetch, parent }) => {
    const { me } = await parent();
    if (me.user.role !== "admin") {
        redirect(307, "/account");
    }

    const get = <T,>(url: string) => sendJson<T>(url, "GET", undefined, fetch).then((r) => r.result?.data ?? null);
    const [devices, settings, presets] = await Promise.all([
        get<OutputDevice[]>("/api/local/devices"),
        get<LocalOutputSettings>("/api/local/settings"),
        get<{ name: string; settings: EqualizerSettings }[]>("/api/local/equalizer/presets"),
    ]);

    return { devices: devices ?? [], settings, presets: presets ?? [] };
};
