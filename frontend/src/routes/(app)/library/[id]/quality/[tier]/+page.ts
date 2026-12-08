import type { PageLoad } from "./$types";
import { get } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { t } from "$lib/i18n/i18n";
import { qualityLevels, tierByKey } from "$lib/utils/quality";
import type { AlbumListRow, ArtistListRow, TrackListRow } from "$lib/types/response/library";

// La fiche d'un niveau de qualité, ou d'un de ses groupes (`?group=24/96`) : les albums
// rangés comme dans la page Qualité, tous leurs titres (POST : un niveau peut compter des
// milliers d'albums), et les artistes de la bibliothèque pour présenter ceux du niveau.
// Seul `group` est lu dans l'adresse : changer de vue (`?vue=`) ne recharge rien.
export const load: PageLoad = async ({ params, url, fetch }) => {
    const base = `/api/libraries/${params.id}`;
    const tier = tierByKey(params.tier);
    const groupe = url.searchParams.get("group");

    const [albums, artists] = await Promise.all([
        sendJson<AlbumListRow[]>(`${base}/albums`, "GET", undefined, fetch),
        sendJson<ArtistListRow[]>(`${base}/artists`, "GET", undefined, fetch),
    ]);
    const niveau = tier ? qualityLevels(albums.result?.data ?? [], get(t)("quality_view.no_format")).find((n) => n.tier.key === tier.key) ?? null : null;
    const choisis = niveau ? (groupe == null ? niveau.albums : niveau.groups.find((g) => g.label === groupe)?.albums ?? null) : null;

    const tracks = choisis?.length
        ? await sendJson<TrackListRow[]>(`${base}/album-tracks`, "POST", { albums: choisis.map((a) => a.id) }, fetch)
        : null;

    return {
        tierKey: tier?.key ?? null,
        groupe,
        niveau,
        albums: choisis ?? [],
        allArtists: artists.result?.data ?? [],
        tracks: tracks?.result?.data ?? [],
        erreur: !niveau || !choisis || (tracks !== null && !tracks.result?.valid),
    };
};
