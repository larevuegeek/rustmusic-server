import { get } from "svelte/store";

import { t, tc } from "$lib/i18n/i18n";
import { sendJson } from "$lib/api/json";
import { versions } from "$lib/stores/library/versions.store";
import { player } from "$lib/stores/player/player.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import { groupTracks } from "$lib/utils/selectionGroups";
import type { TrackListRow } from "$lib/types/response/library";

// Lire ou mettre en file un album, un artiste, un genre, un compositeur, une période
// (repris de la 0.4, actions/queue/QueueAction) : le lecteur du navigateur reçoit des
// fiches de bibliothèque, chargées ici par l'API.

/** Texte au singulier ou au pluriel, nombre au format de la langue. */
function countLabel(n: number, one: string, many: string): string {
    return get(tc)(n, one, many);
}

/** Mélange de Fisher-Yates : `sort(() => Math.random() - 0.5)` favorise l'ordre d'origine. */
export function shuffled<T>(list: T[]): T[] {
    const copy = [...list];
    for (let i = copy.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [copy[i], copy[j]] = [copy[j], copy[i]];
    }
    return copy;
}

/** Lit des titres déjà chargés (une page d'album…), dans l'ordre ou mélangés. */
export function handleTracksPlay(pistes: TrackListRow[], melanger = false, libraryId: number | null = null, index = 0) {
    if (!pistes.length) return;
    player.playList(melanger ? shuffled(pistes) : pistes, melanger ? 0 : index, libraryId);
}

/** Ajoute des titres à la fin de la file, sans interrompre la lecture. */
export function handleTracksEnqueue(pistes: TrackListRow[]) {
    if (!pistes.length) return;
    player.enqueue(pistes);
    toasts.push({ type: "success", title: get(t)("notify.queued"), message: countLabel(pistes.length, "notify.queued_one", "notify.queued_n") });
}

export async function handleAlbumEnqueue(libraryId: number, albumId: string) {
    const pistes = await groupTracks("album", libraryId, albumId);
    if (!pistes.length) return;
    player.playList(pistes, 0, libraryId);
    toasts.push({ type: "success", title: get(t)("notify.album_playing"), message: countLabel(pistes.length, "notify.queue_loaded_one", "notify.queue_loaded_n") });
}

export async function handleAlbumAddToQueue(libraryId: number, albumId: string) {
    handleTracksEnqueue(await groupTracks("album", libraryId, albumId));
}

export async function handleArtistPlay(libraryId: number, artistId: string, melanger = false) {
    handleTracksPlay(await groupTracks("artist", libraryId, artistId), melanger, libraryId);
}

export async function handleArtistAddToQueue(libraryId: number, artistId: string) {
    handleTracksEnqueue(await groupTracks("artist", libraryId, artistId));
}

export async function handleComposerPlay(libraryId: number, name: string, melanger = false) {
    handleTracksPlay(await groupTracks("composer", libraryId, name), melanger, libraryId);
}

export async function handleComposerAddToQueue(libraryId: number, name: string) {
    handleTracksEnqueue(await groupTracks("composer", libraryId, name));
}

export async function handleGenrePlay(libraryId: number, genre: string, melanger = false) {
    handleTracksPlay(await groupTracks("genre", libraryId, genre), melanger, libraryId);
}

/** Cent titres d'un tirage du serveur (GET /mix), déjà variés en artistes. */
async function drawAndPlay(libraryId: number, query: Record<string, string>) {
    const params = new URLSearchParams({ ...query, limit: "100" });
    const { result } = await sendJson<TrackListRow[]>(`/api/libraries/${libraryId}/mix?${params}`);
    handleTracksPlay(result?.data ?? [], false, libraryId);
}

/** Un mix d'époque : une décennie entière, ou une seule année. */
export function handlePeriodMix(libraryId: number, decennie: number, annee: number | null = null) {
    return drawAndPlay(libraryId, annee == null ? { kind: "decennie", decade: String(decennie) } : { kind: "annee", year: String(annee) });
}

/** Cent titres pris au hasard dans des albums donnés, aux seules qualités de `sounds` (un niveau, un de ses groupes), variés en artistes. */
export async function handleAlbumsMix(libraryId: number, albumIds: string[], sounds: string[]) {
    if (albumIds.length === 0) return;
    const { result } = await sendJson<TrackListRow[]>(`/api/libraries/${libraryId}/mix/albums`, "POST", { albums: albumIds.flatMap(get(versions).cardsOf), sounds, limit: 100 });
    handleTracksPlay(result?.data ?? [], false, libraryId);
}

/** Cent titres tirés au hasard dans la bibliothèque. */
export function handleRandomMix(libraryId: number) {
    return drawAndPlay(libraryId, { kind: "hasard" });
}

// ─── Un geste, une lecture (0.4, PlayerAction.isRepeat) ───
// En mode « un clic = lecture », un double-clic envoie `click, click, dblclick` :
// trois demandes pour un seul geste. Une même ligne relancée dans les 700 ms est ignorée.
export const DELAI_REPETITION_MS = 700;
let derniere: { id: string; at: number } | null = null;

/** Lit `liste` à partir de `track` (la file reçoit la liste affichée), une seule fois par geste. */
export function playRow(liste: TrackListRow[], track: TrackListRow, libraryId: number | null) {
    const now = Date.now();
    if (derniere && derniere.id === track.id && now - derniere.at < DELAI_REPETITION_MS) return;
    derniere = { id: track.id, at: now };
    const file = liste.length ? liste : [track];
    player.playList(file, Math.max(0, file.findIndex((x) => x.id === track.id)), libraryId);
}

/** Clic simple sur une ligne, lecture arrêtée : le flux se prépare pour le double-clic (0.4). */
export function preloadRow(track: TrackListRow) {
    const s = get(player);
    if (!s.playing && !s.media) player.preload(track);
}
