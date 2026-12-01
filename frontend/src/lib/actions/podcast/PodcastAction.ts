// Écoute et téléchargement des épisodes (repris de la 0.4, actions/podcast).

import { podcastQueue, type QueuedEpisode } from "$lib/stores/podcast/podcastQueue.store";
import { call } from "$lib/stores/podcast/podcast.store";
import type { Episode } from "$lib/types/response/online";

/** Épisodes non écoutés mis à la suite de celui qu'on lance. */
const MAX_SUITE = 50;

/** L'émission d'un épisode, telle que le lecteur l'affiche. */
export type EpisodeShow = { title: string; cover_path: string | null };

const item = (show: EpisodeShow, episode: Episode): QueuedEpisode => ({ episode, podcastTitle: show.title, coverPath: show.cover_path });

/**
 * Écoute un épisode, là où on l'avait laissé, dans la file des podcasts (la file
 * musique reste intacte) : cet épisode, puis les non écoutés qui le suivent (`suite`).
 */
export function playEpisode(show: EpisodeShow, episode: Episode, suite: Episode[] = []) {
    const next = suite.filter((e) => !e.played && e.id !== episode.id).slice(0, MAX_SUITE);
    podcastQueue.start([episode, ...next].map((e) => item(show, e)));
}

/** « Lire ensuite » : juste après l'épisode en cours (file des podcasts). */
export const playEpisodeNext = (show: EpisodeShow, episode: Episode) => podcastQueue.addNext(item(show, episode));

/** « Ajouter à la file » : à la fin de la file des podcasts. */
export const enqueueEpisode = (show: EpisodeShow, episode: Episode) => podcastQueue.enqueue(item(show, episode));

/** Téléchargement sur le serveur ; la fin se lit dans la liste des épisodes (`file_path`). */
export const downloadEpisode = (id: number) => call(`/api/podcasts/episodes/${id}/download`, "POST");

/** Efface le fichier ; l'épisode reste, prêt à être retéléchargé. Rend les octets libérés. */
export const deleteEpisodeDownload = (id: number) => call<number>(`/api/podcasts/episodes/${id}/download`, "DELETE");
