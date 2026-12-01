import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, GenreView } from "$lib/types/response/library";

// Les genres de la bibliothèque, et ses albums (le pseudo-genre « Sans genre »).
export const load: PageLoad = async ({ params, url, fetch }) => {
    // Ancienne adresse d'un genre (`?genre=`, encore donnée par l'accueil) : sa page.
    const ancien = url.searchParams.get("genre");
    if (ancien) redirect(307, `/library/${params.id}/genres/${encodeURIComponent(ancien)}`);

    const base = `/api/libraries/${params.id}`;
    const [genres, albums] = await Promise.all([
        sendJson<GenreView[]>(`${base}/genres`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
    ]);

    return { genres: genres.result?.data ?? [], albums: albums.result?.data ?? [] };
};
