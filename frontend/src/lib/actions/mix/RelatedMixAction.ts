import { get } from "svelte/store";

import { fetchList } from "#lib/api/notify.ts";
import { t } from "#lib/i18n/i18n.ts";
import { versions } from "#lib/stores/library/versions.store.ts";
import { player } from "#lib/stores/player/player.store.ts";
import { toasts } from "#lib/stores/ui/popin/toast/toast.store.ts";
import { locateOne } from "#lib/utils/trackLocation.ts";
import type { TrackListRow } from "#lib/types/response/library.ts";

// « Lancer un mix » : cinquante titres proches d'un morceau, d'un album ou d'un artiste,
// tirés par le serveur et joués à la place de la file.

type MixSeed = { track: string } | { albums: string[] } | { artist: string };

function sayNothingClose() {
    const tr = get(t);
    toasts.push({ type: "error", title: tr("mix_view.start"), message: tr("mix_view.none_close") });
}

async function playRelatedMix(libraryId: number, seed: MixSeed, name: string) {
    const drawn = await fetchList<TrackListRow>(`/api/libraries/${libraryId}/mix/related`, fetch, seed);
    const tracks = get(versions).shown(drawn);
    if (!tracks.length) return sayNothingClose();
    const tr = get(t);
    player.playList(tracks, 0, libraryId);
    toasts.push({ type: "success", title: tr("mix_view.started"), message: tr("mix_view.started_desc", { n: String(tracks.length), name }) });
}

/** Sans `libraryId` (recherche, dossiers), la bibliothèque est retrouvée d'après le fichier. */
export async function playTrackMix(track: TrackListRow, libraryId: number | null) {
    const library = libraryId ?? (await locateOne(track.path))?.library_id;
    if (library == null) return sayNothingClose();
    await playRelatedMix(library, { track: track.id }, track.title);
}

/** Toutes les fiches de l'album comptent : ses autres qualités, ses disques rangés à part. */
export function playAlbumMix(libraryId: number, albumId: string, title: string) {
    return playRelatedMix(libraryId, { albums: get(versions).cardsOf(albumId) }, title);
}

export function playArtistMix(libraryId: number, artistId: string, name: string) {
    return playRelatedMix(libraryId, { artist: artistId }, name);
}
