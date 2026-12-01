// Réglages de l'habillage : barre repliée, pied réduit, raccourcis masqués,
// ordre des sections… Gardés par profil sur le serveur, comme la 0.4 les
// gardait dans sa table `settings` : ce store n'est qu'une lecture typée
// (booléens, listes) des réglages texte de settingsStore.

import { derived, get } from "svelte/store";

import { settingsStore, type SettingKey } from "$lib/stores/settings/settings.store";

export type ShellSettings = {
    sidebar_collapsed: boolean;
    sidebar_footer_collapsed: boolean;
    pins_hint_dismissed: boolean;
    show_open_buttons: boolean;
    show_liked_in_playlists: boolean;
    show_recent_in_playlists: boolean;
    show_pinned_albums: boolean;
    show_pinned_artists: boolean;
    /** Sections du milieu de la barre, dans l'ordre choisi. */
    sidebar_order: string[];
    /** Lignes de la section Playlists (`playlist:<id>`, `liked`, `recent`). */
    sidebar_playlists_order: string[];
};

type BoolKey = { [K in keyof ShellSettings]: ShellSettings[K] extends boolean ? K : never }[keyof ShellSettings];

const BOOLS: BoolKey[] = [
    "sidebar_collapsed",
    "sidebar_footer_collapsed",
    "pins_hint_dismissed",
    "show_open_buttons",
    "show_liked_in_playlists",
    "show_recent_in_playlists",
    "show_pinned_albums",
    "show_pinned_artists",
];

// Liste JSON abîmée (ancienne version, saisie à la main) : liste vide, l'ordre d'origine revient
function list(value: string): string[] {
    try {
        const parsed = JSON.parse(value);
        return Array.isArray(parsed) ? parsed.filter((v): v is string => typeof v === "string") : [];
    } catch {
        return [];
    }
}

const reader = derived(settingsStore, (s): ShellSettings => ({
    ...(Object.fromEntries(BOOLS.map((k) => [k, s[k] === "true"])) as Record<BoolKey, boolean>),
    sidebar_order: list(s.sidebar_order),
    sidebar_playlists_order: list(s.sidebar_playlists_order),
}));

// Anciens choix de ce navigateur (avant le passage au serveur) : repris une
// fois dans le profil, puis oubliés.
const LEGACY_KEY = "rustmusic.shell";

/** Reprend les réglages laissés en localStorage par une version précédente. */
export async function migrateShellSettings() {
    let saved: Partial<ShellSettings> | null = null;
    try {
        saved = JSON.parse(localStorage.getItem(LEGACY_KEY) ?? "null");
    } catch {
        saved = null;
    }
    if (!saved || typeof saved !== "object") return;

    const values: Partial<Record<SettingKey, string>> = {};
    for (const [key, value] of Object.entries(saved)) {
        if (BOOLS.includes(key as BoolKey) && typeof value === "boolean") values[key as SettingKey] = String(value);
        if ((key === "sidebar_order" || key === "sidebar_playlists_order") && Array.isArray(value) && value.length) {
            values[key] = JSON.stringify(value);
        }
    }
    if (await settingsStore.setMany(values)) {
        try {
            localStorage.removeItem(LEGACY_KEY);
        } catch {
            // stockage indisponible : la reprise se refera, sans dommage
        }
    }
}

export const shellSettings = {
    subscribe: reader.subscribe,
    set<K extends keyof ShellSettings>(key: K, value: ShellSettings[K]) {
        void settingsStore.set(key, Array.isArray(value) ? JSON.stringify(value) : String(value));
    },
    /** Bascule un réglage oui / non. */
    toggle(key: BoolKey) {
        void settingsStore.set(key, get(reader)[key] ? "false" : "true");
    },
    get: () => get(reader),
};
