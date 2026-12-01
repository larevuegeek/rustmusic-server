import { get } from "svelte/store";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import { tagWorkshop } from "$lib/stores/library/tagWorkshop.store";
import type { AlbumDetailRow, TrackListRow } from "$lib/types/response/library";
import type { WorkshopTrack } from "$lib/types/response/tags";

// L'atelier travaille sur les morceaux d'un album (`?album=`), ou sur un jeu de
// chemins venu d'une sélection, d'un dossier ou de l'inventaire (store `tagWorkshop`,
// comme la 0.4 : une liste de chemins ne tient pas dans une URL).
export const load: PageLoad = async ({ params, url, fetch, depends }) => {
    depends("app:workshop");
    const albumId = url.searchParams.get("album");

    let album: AlbumDetailRow | null = null;
    let rows: TrackListRow[] = [];
    let label: string | null = null;
    let from: string | null = null;

    if (albumId) {
        const base = `/api/libraries/${params.id}/albums/${albumId}`;
        const [a, list] = await Promise.all([
            sendJson<AlbumDetailRow>(base, "GET", undefined, fetch),
            sendJson<TrackListRow[]>(`${base}/tracks`, "GET", undefined, fetch),
        ]);
        album = a.result?.data ?? null;
        rows = list.result?.data ?? [];
        label = album?.title ?? null;
        from = `/library/${params.id}/albums/${albumId}`;
    } else {
        const set = get(tagWorkshop);
        if (set?.paths.length) {
            // Les fiches donnent les durées, utiles pour associer une source en ligne
            const { result } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths: set.paths }, fetch);
            const byPath = new Map((result?.data ?? []).map((t) => [t.path, t]));
            rows = set.paths.map((p) => byPath.get(p)).filter((t): t is TrackListRow => !!t);
            label = set.label;
            from = set.from;
        }
    }

    const paths = albumId ? rows.map((t) => t.path) : (get(tagWorkshop)?.paths ?? []);
    const tracks = paths.length ? await sendJson<WorkshopTrack[]>("/api/tags/workshop", "POST", { paths }, fetch) : null;

    return { album, rows, tracks: tracks?.result?.data ?? [], label, from };
};
