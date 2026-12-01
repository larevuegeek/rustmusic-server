import { get, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { toastFailure } from "$lib/api/notify";

// Colonnes et largeurs du tableau des morceaux (réglages `track_columns` et
// `track_column_widths` de la 0.4), partagées par l'onglet Morceaux et les pages
// de détail. Rangées dans les préférences du profil (GET/PUT /api/account/settings) :
// elles suivent l'auditeur d'un appareil à l'autre, comme dans la 0.4.
// Aussi `single_click_play` ('true' | 'false', réglage Général de la 0.4) : un clic
// sur une ligne de morceau la lit, au lieu du double-clic.

export type TrackPrefsKey = "track_columns" | "track_column_widths" | "single_click_play";
type TrackPrefs = Partial<Record<TrackPrefsKey, string>>;

const writer = writable<TrackPrefs>({});
let loaded: Promise<void> | null = null;

/** Lit les préférences une fois par session (les vues l'appellent à leur montage). */
function load(): Promise<void> {
    loaded ??= sendJson<Record<string, string>>("/api/account/settings").then(({ result }) => {
        if (!result?.valid || !result.data) return;
        const { track_columns, track_column_widths, single_click_play } = result.data;
        writer.update((s) => ({ ...s, track_columns, track_column_widths, single_click_play }));
    });
    return loaded;
}

/** Pose une préférence : l'écran suit tout de suite, le serveur ensuite. */
async function set(key: TrackPrefsKey, value: string) {
    const previous = get(writer)[key];
    writer.update((s) => ({ ...s, [key]: value }));
    const outcome = await sendJson("/api/account/settings", "PUT", { settings: { [key]: value } });
    if (!toastFailure(outcome)) writer.update((s) => ({ ...s, [key]: previous }));
}

export const trackPrefs = {
    subscribe: writer.subscribe,
    load,
    set,
};

if (typeof window !== "undefined") void load();
