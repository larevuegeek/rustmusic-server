// Nouveautés présentées après une mise à jour du serveur : quelques diapos par version.
// Textes dans `whats_new.slides.<id>` (titre, texte) des dictionnaires.
//
// Reprises de la 0.4, sans celles qui ne parlent que de l'application de bureau
// (serveurs Jellyfin/Navidrome, sources, finitions macOS, ligne de commande).
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { get } from "svelte/store";

import { settingsStore } from "$lib/stores/settings/settings.store";
import { sidebarOrganize } from "$lib/stores/ui/panels.store";
import type { Library } from "$lib/types/response/library";

/** Version de l'interface web, celle du serveur (backend/Cargo.toml) : à monter à chaque version publiée. */
export const APP_VERSION = "0.5.0";

export type WhatsNewSlide = {
    id: string;
    /** Illustration : icône principale, dégradé, petites icônes autour. */
    icon: string;
    colors: [string, string];
    satellites?: string[];
    /** Image (dans `static/`) à la place de l'icône. */
    image?: string;
    /** Ce qui est pris en charge : pastilles icône + nom qui défilent (à la place des satellites). */
    /** `key` : libellé traduit (`server.*`) à la place de `label`, pour les mots qui en ont besoin. */
    logos?: { icon: string; label: string; key?: string }[];
    /** Bouton « Essayer » : mène à la nouveauté. */
    action?: () => void;
    /** Rappel d'une version précédente : le badge le dit. */
    since?: string;
};

// Réglages « Écoute en ligne » du profil : là où podcasts et radios s'activent.
const ONLINE_SETTINGS = "/account/settings/online";
const podcastsEnabled = () => get(settingsStore).podcasts === "true";
const radiosEnabled = () => get(settingsStore).radios === "true";

/** La bibliothèque ouverte, sinon celle par défaut. */
function currentLibrary(): number | null {
    const libraries = (page.data.libraries ?? []) as Library[];
    return (libraries.find((l) => l.id === Number(page.params.id)) ?? libraries.find((l) => l.is_default) ?? libraries[0])?.id ?? null;
}

const RELEASES: Record<string, WhatsNewSlide[]> = {
    "0.5.0": [
        {
            id: "radios",
            icon: "material-symbols:radio-outline-rounded",
            colors: ["#f97316", "#e11d48"],
            satellites: ["material-symbols:history-rounded", "material-symbols:high-quality-outline-rounded", "material-symbols:cast-rounded"],
            logos: [
                { icon: "material-symbols:public", label: "Radio Browser" },
                { icon: "material-symbols:history-rounded", label: "Historique", key: "server.wn_history" },
                { icon: "material-symbols:high-quality-outline-rounded", label: "AAC · MP3 · HLS" },
                { icon: "material-symbols:cast-rounded", label: "UPnP" },
                { icon: "simple-icons:sonos", label: "Sonos" },
                { icon: "material-symbols:music-note-rounded", label: "Titre en direct", key: "server.wn_live_title" },
            ],
            action: () => goto(radiosEnabled() ? "/radios" : ONLINE_SETTINGS),
        },
        {
            id: "podcasts",
            icon: "material-symbols:podcasts-rounded",
            colors: ["#8b5cf6", "#c026d3"],
            satellites: ["material-symbols:search-rounded", "material-symbols:rss-feed-rounded", "material-symbols:trophy-outline-rounded"],
            logos: [
                { icon: "simple-icons:applepodcasts", label: "Apple Podcasts" },
                { icon: "material-symbols:rss-feed-rounded", label: "RSS" },
                { icon: "material-symbols:trophy-outline-rounded", label: "Top 100" },
                { icon: "material-symbols:download-rounded", label: "Hors ligne", key: "server.wn_offline" },
                { icon: "material-symbols:upload-file-outline-rounded", label: "OPML" },
            ],
            action: () => goto(podcastsEnabled() ? "/podcasts" : ONLINE_SETTINGS),
        },
        {
            id: "podcast_listening",
            icon: "material-symbols:download-for-offline-rounded",
            colors: ["#6366f1", "#0ea5e9"],
            satellites: ["material-symbols:bolt-rounded", "material-symbols:replay-rounded", "material-symbols:queue-music-rounded"],
            action: () => goto(podcastsEnabled() ? "/podcasts/downloads" : ONLINE_SETTINGS),
        },
        {
            id: "podcast_preview",
            icon: "material-symbols:star-rounded",
            colors: ["#f59e0b", "#e11d48"],
            satellites: ["material-symbols:visibility-outline-rounded", "material-symbols:more-horiz", "material-symbols:keep-rounded"],
            action: () => goto(podcastsEnabled() ? "/podcasts" : ONLINE_SETTINGS),
        },
        {
            id: "sidebar_organize",
            icon: "material-symbols:swap-vert-rounded",
            colors: ["#10b981", "#0d9488"],
            satellites: ["material-symbols:drag-indicator", "material-symbols:queue-music-rounded", "material-symbols:favorite-rounded"],
            action: () => sidebarOrganize.set(true),
        },
        {
            id: "folder_covers",
            icon: "material-symbols:folder-rounded",
            colors: ["#f59e0b", "#d97706"],
            satellites: ["material-symbols:album", "material-symbols:photo-library-rounded", "material-symbols:high-quality-outline-rounded"],
            action: () => {
                const id = currentLibrary();
                if (id) goto(`/library/${id}/folders`);
            },
        },
        {
            id: "lastfm",
            icon: "simple-icons:lastdotfm",
            colors: ["#e11d48", "#f97316"],
            satellites: ["material-symbols:graphic-eq-rounded", "material-symbols:history-rounded", "material-symbols:public"],
            logos: [
                { icon: "simple-icons:lastdotfm", label: "Last.fm" },
                { icon: "material-symbols:graphic-eq-rounded", label: "ListenBrainz" },
            ],
            action: () => goto("/account/settings/online#scrobble"),
        },
        {
            id: "m4a_tags",
            icon: "material-symbols:sell-outline-rounded",
            colors: ["#10b981", "#0ea5e9"],
            satellites: ["material-symbols:music-note-rounded", "material-symbols:image-outline-rounded", "material-symbols:verified-outline-rounded"],
        },
        {
            id: "composers",
            icon: "material-symbols:stylus-note-rounded",
            colors: ["#10b981", "#0ea5e9"],
            satellites: ["material-symbols:piano-rounded", "material-symbols:mic-external-on-outline-rounded", "material-symbols:search-rounded"],
            action: () => {
                const id = currentLibrary();
                if (id) goto(`/library/${id}/composers`);
            },
        },
    ],
};

/** Les grandes nouveautés de la première version publique, rappelées après celles de chaque version. */
const RECALLED = "0.5.0";

export const slidesFor = (version: string): WhatsNewSlide[] => {
    const own = RELEASES[version] ?? [];
    if (!own.length || version === RECALLED) return own;
    return [...own, ...(RELEASES[RECALLED] ?? []).map((s) => ({ ...s, since: RECALLED }))];
};
