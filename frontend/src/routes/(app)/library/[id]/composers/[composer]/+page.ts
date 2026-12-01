import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, ArtistListRow, ComposerView, TrackListRow } from "$lib/types/response/library";

// Page d'un compositeur (tag `composer`) : ses morceaux, et de quoi en tirer ses albums,
// ses interprètes et sa photo (liste des compositeurs, ou l'artiste du même nom).
export const load: PageLoad = async ({ params, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    // Déjà décodé par SvelteKit.
    const name = params.composer;
    const [tracks, composers, albums, artists] = await Promise.all([
        sendJson<TrackListRow[]>(`${base}/composer-tracks?name=${encodeURIComponent(name)}`, "GET", undefined, fetch),
        sendJson<ComposerView[]>(`${base}/composers`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        sendJson<ArtistListRow[]>(`${base}/artists`, "GET", undefined, fetch),
    ]);

    const k = name.trim().toLowerCase();
    return {
        name,
        tracks: tracks.result?.data ?? [],
        failed: !tracks.result?.valid,
        composer: (composers.result?.data ?? []).find((c) => c.name.trim().toLowerCase() === k) ?? null,
        albums: albums.result?.data ?? [],
        artists: artists.result?.data ?? [],
    };
};
