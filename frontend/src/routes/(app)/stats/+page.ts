import type { PageLoad } from "./$types";

import { sendJson } from "$lib/api/json";
import type { Library, LibraryStats } from "$lib/types/response/library";

// Les morceaux les plus écoutés arrivent avec leur pochette (entity/library/library_stats.rs).
export type StatsData = Omit<LibraryStats, "top_played"> & {
    top_played: { title: string; artist: string | null; play_count: number; thumbnail_path?: string | null }[];
};

// Statistiques d'une bibliothèque, comme la page « Statistiques » de la 0.4 : celle de
// l'adresse (`?library=`), sinon celle par défaut du profil, sinon la première.
export const load: PageLoad = async ({ parent, url, fetch, depends }) => {
    // Relues après chaque écoute comptée (player.store).
    depends("app:stats");
    const { libraries } = await parent();
    const list = libraries as Library[];
    const asked = Number(url.searchParams.get("library"));
    const library = list.find((l) => l.id === asked) ?? list.find((l) => l.is_default) ?? list[0] ?? null;

    if (!library) return { library: null, stats: null };

    const { result } = await sendJson<StatsData>(`/api/libraries/${library.id}/stats`, "GET", undefined, fetch);
    return { library, stats: result?.data ?? null };
};
