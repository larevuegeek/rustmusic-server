// File des épisodes (0.4), à part de la file musique : active tant qu'un
// épisode lancé depuis les pages podcasts joue. Le lecteur du navigateur ne
// connaît qu'un média à la fois : ce store le relaie, l'épisode fini, au
// suivant de la file. Relancer de la musique (ou un autre média) la met de côté.

import { derived, get, writable } from "svelte/store";

import { playEpisode as playMedia } from "$lib/components/online/play";
import { player, playerTime, type PlayerState, type PlayerTime } from "$lib/stores/player/player.store";
import type { Episode } from "$lib/types/response/online";

export type QueuedEpisode = { episode: Episode; podcastTitle: string; coverPath: string | null };

type PodcastQueueState = { items: QueuedEpisode[]; index: number; active: boolean };

const writer = writable<PodcastQueueState>({ items: [], index: -1, active: false });

// L'épisode demandé au lecteur, pas encore arrivé : l'ancien média ne doit pas faire croire à un abandon
let pending: number | null = null;

function playAt(index: number) {
    const s = get(writer);
    const item = s.items[index];
    if (!item) return;
    pending = item.episode.id;
    writer.set({ ...s, index, active: true });
    void playMedia(item.episode, item.podcastTitle, item.coverPath);
}

// Le lecteur fait la fin d'un épisode (position remise à zéro, lecture arrêtée) :
// le suivant de la file part. Une pause garde sa position, elle ne compte pas.
// Position comprise : la fin se lit au retour de la position à zéro.
type Snapshot = PlayerState & PlayerTime;
let before: Snapshot | null = null;
derived([player, playerTime], ([$player, $time]): Snapshot => ({ ...$player, ...$time })).subscribe((now) => {
    const prev = before;
    before = now;
    const s = get(writer);
    if (!s.active) return;

    const id = now.media?.kind === "episode" ? now.media.episodeId : null;
    if (pending !== null) {
        if (id !== pending) return;
        pending = null;
    }
    if (id == null) {
        // Musique, radio, fichier : la file des épisodes se met de côté
        if (now.media || now.index >= 0) writer.set({ ...s, active: false });
        return;
    }
    // Un épisode lancé d'ailleurs : la file le suit s'il en fait partie, sinon elle s'efface
    const at = s.items.findIndex((x) => x.episode.id === id);
    if (at < 0) {
        writer.set({ ...s, active: false });
        return;
    }
    if (at !== s.index) writer.set({ ...s, index: at });

    const sameEpisode = prev?.media?.kind === "episode" && prev.media.episodeId === id;
    // La pause de fin arrive avant la fin elle-même : seul le saut de la toute fin à zéro compte
    const ended = sameEpisode && !now.playing && now.position === 0 && prev!.position > 0
        && (prev!.duration <= 0 || prev!.position >= prev!.duration - 5);
    if (ended && at + 1 < s.items.length) playAt(at + 1);
});

export const podcastQueue = {
    subscribe: writer.subscribe,

    /** Nouvelle file : l'épisode lancé, puis sa suite. */
    start(items: QueuedEpisode[]) {
        writer.set({ items, index: -1, active: false });
        playAt(0);
    },

    /** « Lire ensuite » : juste après l'épisode en cours. */
    addNext(item: QueuedEpisode) {
        writer.update((s) => {
            const current = s.items[s.index];
            const items = s.items.filter((x) => x.episode.id !== item.episode.id);
            const at = Math.min(items.length, items.findIndex((x) => x.episode.id === current?.episode.id) + 1);
            items.splice(at, 0, item);
            return { ...s, items, index: items.findIndex((x) => x.episode.id === current?.episode.id) };
        });
    },

    /** « Ajouter à la file » : à la fin. */
    enqueue(item: QueuedEpisode) {
        writer.update((s) => (s.items.some((x) => x.episode.id === item.episode.id) ? s : { ...s, items: [...s.items, item] }));
    },
};
