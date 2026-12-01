import { readableArtists } from "$lib/utils/text";
import type { RecentFile } from "$lib/types/response/playlist";

/** Un album de l'historique : les morceaux écoutés, du plus récent au plus ancien. */
export type AlbumEcoute = {
    cle: string;
    album: string;
    artiste: string | null;
    pochette: string | null;
    pistes: RecentFile[];
    derniereEcoute: string;
};

const normalize = (s: string | null | undefined) => (s ?? "").trim().toLowerCase();

/**
 * Regroupe l'historique par album, dans l'ordre de la dernière écoute (repris
 * de la 0.4). L'artiste de l'album sert de clé : une compilation reste un seul
 * album. Un morceau sans album forme son propre groupe.
 */
export function groupByAlbum(history: RecentFile[]): AlbumEcoute[] {
    const groups = new Map<string, AlbumEcoute>();
    for (const r of history) {
        const artiste = readableArtists(r.album_artist) ?? readableArtists(r.artist);
        const cle = r.album ? `${normalize(r.album)}|${normalize(artiste)}` : `piste:${r.path}`;
        const g = groups.get(cle);
        if (g) {
            g.pistes.push(r);
            g.pochette ??= r.thumbnail_path;
            continue;
        }
        groups.set(cle, {
            cle,
            album: r.album ?? r.title ?? "",
            artiste,
            pochette: r.thumbnail_path,
            pistes: [r],
            derniereEcoute: r.last_played_at,
        });
    }
    return [...groups.values()];
}
