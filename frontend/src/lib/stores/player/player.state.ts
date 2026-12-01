// État du lecteur du navigateur, réparti en trois stores selon leur rythme :
// - `state` : file, morceau en cours, réglages de lecture (change rarement) ;
// - `time` : position et durée (plusieurs fois par seconde pendant la lecture) ;
// - `currentTrack` : le seul morceau en cours et son état lecture/pause, lu par
//   chaque ligne des listes : des milliers de lignes ne se recalculent plus au
//   rythme de la position, ni à chaque modification de la file.

import { readable, writable } from "svelte/store";

import type { TrackListRow } from "$lib/types/response/library";
import type { RadioStation } from "$lib/types/response/online";

export type RepeatMode = "off" | "all" | "one";

/**
 * Une écoute hors de la file : radio (flux relayé, sans durée) ou épisode de
 * podcast (position et vitesse retenues par le serveur). La file reste en place.
 */
export type Media = {
    /** `file` : un fichier de cet appareil, ouvert depuis la barre latérale (Fichier, Dossier). */
    kind: "radio" | "episode" | "file";
    title: string;
    subtitle: string | null;
    /** Image affichable directement (URL). */
    image: string | null;
    src: string;
    /** Liste HLS (radio) : lue par hls.js quand le navigateur ne la lit pas lui-même. */
    hls?: boolean;
    episodeId?: number;
    /** Reprise et vitesse d'un épisode. */
    start?: number;
    rate?: number;
    duration?: number;
    /** Radio : la station (favorites, précédente / suivante) et sa fiche enregistrée. */
    station?: RadioStation;
    radioId?: number | null;
    logoPath?: string | null;
};

export type PlayerState = {
    media: Media | null;
    queue: TrackListRow[];
    index: number;
    libraryId: number | null;
    playing: boolean;
    volume: number;
    shuffle: boolean;
    repeat: RepeatMode;
    error: string | null;
    /** Arrêt programmé : heure (ms) ou fin du morceau en cours. */
    sleepAt: number | "track" | null;
    /** Radio reprise après une pause : secondes de retard sur le direct. */
    liveDelay: number;
    /** Lecture demandée, son pas encore là (flux qui arrive, radio qui se connecte). */
    buffering: boolean;
};

/** Position et durée de ce qui joue, en secondes. */
export type PlayerTime = {
    position: number;
    duration: number;
};

/** Le morceau de la file en cours (aucun pendant une radio, un épisode ou un fichier). */
export type CurrentTrack = {
    id: string | null;
    path: string | null;
    playing: boolean;
};

export const VOLUME_KEY = "rustmusic.volume";

function savedVolume(): number {
    try {
        const value = Number(localStorage.getItem(VOLUME_KEY));
        return value >= 0 && value <= 1 && localStorage.getItem(VOLUME_KEY) !== null ? value : 0.8;
    } catch {
        return 0.8;
    }
}

export const state = writable<PlayerState>({
    media: null,
    queue: [],
    index: -1,
    libraryId: null,
    playing: false,
    volume: savedVolume(),
    shuffle: false,
    repeat: "off",
    error: null,
    sleepAt: null,
    liveDelay: 0,
    buffering: false,
});

export const time = writable<PlayerTime>({ position: 0, duration: 0 });

/** Ne prévient ses abonnés que si le morceau ou l'état lecture/pause change. */
function createCurrentTrack() {
    let last: CurrentTrack = { id: null, path: null, playing: false };
    return readable<CurrentTrack>(last, (set) =>
        state.subscribe((s) => {
            const track = s.media ? null : (s.queue[s.index] ?? null);
            const next: CurrentTrack = { id: track?.id ?? null, path: track?.path ?? null, playing: s.playing };
            if (next.id === last.id && next.path === last.path && next.playing === last.playing) return;
            last = next;
            set(next);
        }),
    );
}

export const currentTrack = createCurrentTrack();
