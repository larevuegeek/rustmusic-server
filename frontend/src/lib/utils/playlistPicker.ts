// Menu « Ajouter à une playlist » du lecteur : les dernières utilisées en tête, et une
// recherche dès qu'il y a beaucoup de playlists.
import type { Playlist } from "#lib/types/response/playlist.ts";
import { highlight } from "#lib/utils/genreFilter.ts";

/** Nombre de playlists à partir duquel la recherche et les groupes apparaissent. */
export const SEARCH_FROM = 8;
const RECENT = 3;

type Pickable = Pick<Playlist, "id" | "name" | "created_at" | "updated_at">;

export type PlaylistGroup<P> = { title: "menu.playlists_recent" | "menu.playlists_other" | null; playlists: P[] };

/** Dernière modification (un ajout compte), sinon la création. */
const usedAt = (p: Pickable) => p.updated_at ?? p.created_at ?? "";

/** Les groupes affichés ; `query` ne vaut que si le champ de recherche est proposé. */
export function playlistGroups<P extends Pickable>(playlists: P[], query: string): PlaylistGroup<P>[] {
    if (playlists.length < SEARCH_FROM) return [{ title: null, playlists }];
    if (query.trim()) return [{ title: null, playlists: playlists.filter((p) => highlight(p.name, query).some((part) => part.hit)) }];
    const recent = [...playlists].sort((a, b) => (usedAt(a) < usedAt(b) ? 1 : usedAt(a) > usedAt(b) ? -1 : 0)).slice(0, RECENT);
    return [
        { title: "menu.playlists_recent", playlists: recent },
        { title: "menu.playlists_other", playlists: playlists.filter((p) => !recent.includes(p)) },
    ];
}
