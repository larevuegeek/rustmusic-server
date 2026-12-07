// Les sections d'une bibliothèque (repris de la 0.4, config/libraryTabs) : leur nom,
// leur icône, et la dernière visitée, pour rouvrir la bibliothèque au même endroit.
// Le serveur y ajoute ses vues propres (statistiques, gestion, atelier de tags). Playlists
// n'est pas une section de la bibliothèque (elles sont au profil) mais se coche comme elles.

import { readLocal, writeLocal } from "$lib/utils/storage";

export type LibraryTabKey = "tracks" | "albums" | "artists" | "genres" | "years" | "quality" | "folders" | "mixes" | "playlists" | "stats" | "manage" | "tags";

export type LibraryTab = { key: LibraryTabKey; labelKey: string; icon: string };

export const ONGLETS_BIBLIOTHEQUE: LibraryTab[] = [
    { key: "tracks", labelKey: "library.tracks", icon: "material-symbols:music-note-rounded" },
    { key: "artists", labelKey: "library.artists", icon: "material-symbols:mic-external-on-outline-rounded" },
    { key: "albums", labelKey: "library.albums", icon: "material-symbols:album-outline-rounded" },
    { key: "genres", labelKey: "library.genres", icon: "material-symbols:sell-outline-rounded" },
    { key: "years", labelKey: "library.years", icon: "material-symbols:calendar-month-outline-rounded" },
    { key: "quality", labelKey: "library.quality", icon: "material-symbols:high-quality-outline-rounded" },
    { key: "folders", labelKey: "nav.folders", icon: "material-symbols:folder-outline-rounded" },
    { key: "mixes", labelKey: "library.mixes", icon: "material-symbols:shuffle-rounded" },
    // Hors bibliothèque : voir `tabLink`.
    { key: "playlists", labelKey: "nav.playlists", icon: "material-symbols:queue-music-rounded" },
    // Vues propres au serveur
    { key: "stats", labelKey: "stats.title", icon: "material-symbols:bar-chart-rounded" },
    { key: "manage", labelKey: "library_head.manage", icon: "material-symbols:tune-rounded" },
    { key: "tags", labelKey: "workshop.title", icon: "material-symbols:table-edit-outline-rounded" },
];

const PAR_CLE = new Map(ONGLETS_BIBLIOTHEQUE.map((o) => [o.key, o]));

/** Sections où l'on rouvre une bibliothèque (pas l'atelier ni la gestion, écrans de travail). */
const MEMORISABLES: LibraryTabKey[] = ["tracks", "albums", "artists", "genres", "years", "quality", "folders", "mixes"];

/** La section ouverte, d'après l'URL ; les compositeurs sont un rayon des artistes (0.4). */
export function ongletCourant(pathname: string): LibraryTabKey | null {
    if (pathname === "/playlists" || pathname.startsWith("/playlist/")) return "playlists";
    const segments = pathname.split("/").filter(Boolean);
    if (segments[0] !== "library") return null;
    const cle = segments[2];
    if (!cle) return "tracks";
    if (cle === "composers") return "artists";
    return PAR_CLE.has(cle as LibraryTabKey) ? (cle as LibraryTabKey) : null;
}

/** L'adresse d'une section : celles de la bibliothèque, et Playlists qui n'en dépend pas. */
export function tabLink(libraryId: number, cle: LibraryTabKey): string {
    return cle === "playlists" ? "/playlists" : `/library/${libraryId}/${cle}`;
}

/** Retenu pour rouvrir la bibliothèque sur la dernière section. */
export function rememberTab(libraryId: number, cle: LibraryTabKey | null) {
    if (cle && MEMORISABLES.includes(cle)) writeLocal(`lib-tab-${libraryId}`, cle);
}

export function lastTab(libraryId: number): LibraryTabKey {
    const cle = readLocal(`lib-tab-${libraryId}`, null) as LibraryTabKey | null;
    return cle && MEMORISABLES.includes(cle) ? cle : "tracks";
}
