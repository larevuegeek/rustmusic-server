import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import { recent } from "$lib/stores/recent/recent.store";
import { liked } from "$lib/stores/playlist/like.store";
import { settingsStore } from "$lib/stores/settings/settings.store";
import type { AlbumListRow, GenreMix, GenreView, LibraryStats } from "$lib/types/response/library";
import type { CollectionCovers } from "$lib/types/response/playlist";

// L'accueil (design 0.4) : la bibliothèque par défaut du profil — chiffres,
// genres, genres à mix, albums —, les pochettes des playlists, et les stores
// partagés (historique, titres aimés, réglages) chargés avant le premier
// affichage. Relancé après chaque scan (invalidateAll du suivi des tâches).
export const load: PageLoad = async ({ parent, fetch }) => {
    const { libraries } = await parent();
    const library = libraries.find((l) => l.is_default) ?? libraries[0] ?? null;
    const base = library ? `/api/libraries/${library.id}` : null;

    const get = <T,>(url: string | null) =>
        url ? sendJson<T>(url, "GET", undefined, fetch).then((r) => r.result?.data ?? null) : Promise.resolve(null);

    const [stats, genres, mixGenres, albums, covers] = await Promise.all([
        get<LibraryStats>(base && `${base}/stats`),
        get<GenreView[]>(base && `${base}/genres`),
        get<GenreMix[]>(base && `${base}/mix-genres`),
        get<AlbumListRow[]>(base && `${base}/albums`),
        get<CollectionCovers[]>("/api/libraries/sidebar/covers"),
        recent.refresh(fetch),
        liked.load(fetch),
        settingsStore.load(fetch),
    ]);

    return {
        library,
        stats,
        // Les plus fournis d'abord : l'accueil n'en montre que six
        genres: [...(genres ?? [])].sort((a, b) => b.total_tracks - a.total_tracks),
        mixGenres: mixGenres ?? [],
        albums: albums ?? [],
        playlistCovers: Object.fromEntries((covers ?? []).map((c) => [c.key, c.covers])) as Record<string, string[]>,
    };
};
