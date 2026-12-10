import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { AlbumListRow, GenreView } from "$lib/types/response/library";
import { genresQuery, readFilters } from "$lib/utils/genreFilter";

// Les genres de la bibliothèque, et ses albums (le pseudo-genre « Sans genre »). Avec des
// filtres de titres dans l'adresse (décennies, qualité, formats), les mêmes genres comptés
// sur les seuls titres retenus : leurs cartes en montrent les chiffres et les pochettes.
export const load: PageLoad = async ({ params, url, fetch }) => {
    // Ancienne adresse d'un genre (`?genre=`, encore donnée par l'accueil) : sa page.
    const ancien = url.searchParams.get("genre");
    if (ancien) redirect(307, `/library/${params.id}/genres/${encodeURIComponent(ancien)}`);

    const base = `/api/libraries/${params.id}`;
    const filtres = genresQuery(readFilters(url.searchParams));
    const [genres, albums, filtered] = await Promise.all([
        sendJson<GenreView[]>(`${base}/genres`, "GET", undefined, fetch),
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        filtres ? sendJson<GenreView[]>(`${base}/genres${filtres}`, "GET", undefined, fetch) : null,
    ]);

    return {
        genres: genres.result?.data ?? [],
        albums: albums.result?.data ?? [],
        filtered: filtered ? (filtered.result?.data ?? []) : null,
    };
};
