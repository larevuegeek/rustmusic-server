import { t } from "#lib/i18n/i18n.ts";
import { get } from "svelte/store";

import { renewSession } from "#lib/api/http.ts";
import { sendJson } from "#lib/api/json.ts";
import { sendOrToast } from "#lib/api/notify.ts";
import { settingsStore } from "#lib/stores/settings/settings.store.ts";
import { moreLike } from "#lib/stores/player/endless.ts";
import { attachHls, detachHls } from "#lib/stores/player/hls.ts";
import { finishListening, followListening, moveListening, startListening } from "#lib/stores/player/listening.ts";
import { announce, setupMediaSession } from "#lib/stores/player/mediaSession.ts";
import { currentTrack, state, time, VOLUME_KEY, type Media, type PlayerState } from "#lib/stores/player/player.state.ts";
import { alreadyRemembered, flushAll, flushPosition, loadSavedQueue, persistQueue, rememberMedia, savePosition, startPosition } from "#lib/stores/player/queueSync.ts";
import { streamUrl } from "#lib/stores/player/stream.ts";
import type { TrackListRow } from "#lib/types/response/library.ts";
import { coverUrl } from "#lib/utils/cover.ts";
import { shuffledQueue, unshuffledQueue } from "#lib/utils/queueOrder.ts";
import { writeLocal } from "#lib/utils/storage.ts";

export { lossyBitrate } from "#lib/stores/player/stream.ts";
export { currentTrack };
export type { CurrentTrack, Media, PlayerState, PlayerTime, RepeatMode } from "#lib/stores/player/player.state.ts";

/** Position et durée de ce qui joue : à part, elles changent plusieurs fois par seconde. */
export const playerTime = { subscribe: time.subscribe };

// Le lecteur du navigateur : un élément <audio> alimenté par
// GET /api/stream/{track_id} (le serveur envoie le fichier tel quel quand le
// navigateur sait le lire, sinon le transcode en FLAC). File d'attente,
// aléatoire, répétition. Autour de lui, dans ce dossier : `queueSync` (ce que le
// serveur garde), `listening` (compteur et suivi d'écoute), `mediaSession`
// (commandes du système), `hls` (radios HLS).

let audio: HTMLAudioElement | null = null;

// Un flux remplacé en cours de morceau (autre qualité, session renouvelée) : la seconde
// où il reprendra, une fois prêt. D'ici là, son départ à zéro ne compte pas.
let resumeAt: { src: string; position: number } | null = null;

// Radio : l'heure de la pause, pour compter le retard sur le direct à la reprise
let pausedAt: number | null = null;

// Fichiers de cet appareil (Fichier, Dossier de la barre latérale) : lus par
// adresse locale (blob:), l'un après l'autre, sans toucher à la file du serveur.
let localFiles: File[] = [];
let localIndex = 0;
let localUrl: string | null = null;

function releaseLocal() {
    if (localUrl) URL.revokeObjectURL(localUrl);
    localUrl = null;
}

// Flux transcodé (DSD, APE…) : pas de reprise par octets, le serveur le fait
// repartir d'une position (`start`). `offset` est cette position : l'élément
// audio compte depuis zéro, le lecteur affiche offset + currentTime.
let offset = 0;

/** L'élément audio, créé au premier usage (navigateur uniquement). */
function element(): HTMLAudioElement {
    if (audio) return audio;
    audio = createElement();
    setupMediaSession({
        play: startPlaying,
        pause: () => element().pause(),
        next: () => next(),
        previous,
        seek: (seconds) => player.seek(seconds),
    });
    return audio;
}

/** Un élément audio ; ses événements ne comptent que tant qu'il est l'élément en cours. */
function createElement(): HTMLAudioElement {
    const el = new Audio();
    el.preload = "auto";
    el.volume = get(state).volume;
    const live = (handler: () => void) => () => {
        if (el === audio) handler();
    };

    el.addEventListener("timeupdate", live(() => {
        if (resumeAt?.src === el.src) return;
        const position = offset + el.currentTime;
        time.update((tm) => ({ ...tm, position }));
        savePosition(position);
        const track = get(state).media ? null : current();
        if (track) {
            followListening(track, position);
            void extendQueue();
            preloadNext(position);
        }
        if (retriedAt !== null && position > retriedAt + RETRY_AGAIN_SECONDS) retriedAt = null;
        checkSleep();
    }));
    el.addEventListener("durationchange", live(() => {
        const { media } = get(state);
        const reported = Number.isFinite(el.duration) ? offset + el.duration : 0;
        // Un morceau transcodé annonce sa durée restante : celle de sa fiche fait foi. Un épisode,
        // l'inverse : son flux RSS n'annonce qu'une durée approchée.
        const duration = media ? reported || (media.duration ?? 0) : (current()?.duration ?? 0) || reported;
        time.update((tm) => ({ ...tm, duration }));
    }));
    // Une radio reprise après une pause repart de ce qu'elle avait gardé : le retard s'accumule
    el.addEventListener("play", live(() => {
        const behind = pausedAt !== null && get(state).media?.kind === "radio" ? (Date.now() - pausedAt) / 1000 : 0;
        pausedAt = null;
        state.update((s) => ({ ...s, playing: true, liveDelay: s.liveDelay + behind }));
    }));
    el.addEventListener("pause", live(() => {
        void flushPosition();
        if (get(state).media?.kind === "radio") pausedAt = Date.now();
        state.update((s) => ({ ...s, playing: false, buffering: false }));
    }));
    el.addEventListener("waiting", live(() => state.update((s) => ({ ...s, buffering: true }))));
    el.addEventListener("playing", live(() => state.update((s) => ({ ...s, buffering: false }))));
    el.addEventListener("ended", live(onEnded));
    el.addEventListener("error", live(() => void onError()));
    return el;
}

/** Vide un élément audio : il ne garde ni son, ni connexion ouverte. */
function release(el: HTMLAudioElement) {
    el.pause();
    el.removeAttribute("src");
    el.load();
}

function play(el: HTMLAudioElement) {
    el.play().catch(() => state.update((s) => ({ ...s, playing: false })));
}

/** À l'arrivée de la durée du flux en cours, sauf s'il a changé entre-temps. */
function onceLoaded(el: HTMLAudioElement, then: () => void) {
    const src = el.src;
    el.addEventListener("loadedmetadata", () => {
        if (el === audio && el.src === src) then();
    }, { once: true });
}

/** Change le flux du morceau en cours : il reprend à `position`, sans repasser par zéro à l'écran. */
function replaceStream(el: HTMLAudioElement, trackId: string, position: number) {
    offset = 0;
    el.src = streamUrl(trackId);
    const { src } = el;
    resumeAt = { src, position };
    onceLoaded(el, () => {
        // Déplacé à la main pendant l'attente : c'est ce choix-là qui reste
        if (resumeAt?.src === src) player.seek(position);
    });
}

// ─── Flux préparés d'avance ───
// L'enchaînement : le morceau suivant est chargé dans un second élément les
// dernières secondes du morceau en cours, puis prend la relève dès la fin
// (ni attente réseau, ni début de décodage entre les deux).

type Prepared = { index: number; id: string; el: HTMLAudioElement };

let preloaded: Prepared | null = null;
// Morceau cliqué une fois pendant l'arrêt (0.4) : son flux se prépare, le double-clic part sans attente.
let warmed: Omit<Prepared, "index"> | null = null;
const PRELOAD_SECONDS = 20;

function prepare(track: TrackListRow): Omit<Prepared, "index"> {
    const el = createElement();
    el.src = streamUrl(track.id);
    el.load();
    return { id: track.id, el };
}

/** Les dernières secondes d'un morceau : le suivant se charge à côté. */
function preloadNext(position: number) {
    const s = get(state);
    if (preloaded || settingsStore.get("gapless") === "false") return;
    if (s.repeat === "one" || s.sleepAt === "track" || get(time).duration - position > PRELOAD_SECONDS) return;
    const index = nextIndex(s);
    const track = index === null ? null : s.queue[index];
    if (index !== null && track) preloaded = { index, ...prepare(track) };
}

function dropWarmed() {
    if (warmed) release(warmed.el);
    warmed = null;
}

/** La file ou la répétition a changé : le suivant n'est peut-être plus celui qui se prépare. */
function dropPreloaded() {
    if (preloaded) release(preloaded.el);
    preloaded = null;
}

/** Le flux déjà prêt de ce morceau, retiré de la réserve ; pas s'il est tombé en erreur (session expirée). */
function takePrepared(index: number, id: string): HTMLAudioElement | null {
    if (preloaded?.index === index && preloaded.id === id && !preloaded.el.error) {
        const { el } = preloaded;
        preloaded = null;
        return el;
    }
    if (warmed?.id === id && !warmed.el.error) {
        const { el } = warmed;
        warmed = null;
        return el;
    }
    return null;
}

// ─── Morceaux de la file ───

function current(): TrackListRow | null {
    const s = get(state);
    return s.queue[s.index] ?? null;
}

/** Joue le titre `index` de la file. */
function load(index: number) {
    const track = get(state).queue[index];
    if (!track) return;

    // Le suivant préparé prend la relève ; sinon l'élément en cours change de source
    detachHls();
    releaseLocal();
    localFiles = [];
    let el = element();
    const ready = takePrepared(index, track.id);
    if (ready) {
        const previousEl = el;
        audio = el = ready;
        release(previousEl);
    } else {
        el.src = streamUrl(track.id);
    }
    dropPreloaded();
    dropWarmed();
    forgetEndless();
    offset = 0;
    resumeAt = null;
    retriedAt = null;
    state.update((s) => ({ ...s, media: null, index, error: null }));
    rememberMedia(null);
    startPosition(0);
    time.set({ position: 0, duration: track.duration ?? 0 });
    el.playbackRate = 1;
    el.volume = get(state).volume;
    startListening(track);
    play(el);
    announceTrack(track);
    void sendJson<{ duration: number } | null>("/api/playback/recent", "POST", { path: track.path }).then(({ result }) => {
        if (result?.valid && result.data) correctDuration(track.path, result.data.duration);
    });
    persistQueue();
}

/** La bibliothèque gardait une durée fausse : la file et la barre de lecture prennent la vraie. */
function correctDuration(path: string, duration: number) {
    state.update((s) => ({ ...s, queue: s.queue.map((t) => (t.path === path ? { ...t, duration } : t)) }));
    if (!get(state).media && current()?.path === path) time.update((tm) => ({ ...tm, duration }));
}

function announceTrack(track: TrackListRow) {
    announce({ title: track.title, artist: track.artist, album: track.album, image: coverUrl(track.thumbnail_path) });
}

/** L'onglet se ferme pendant l'écoute : la position part avec lui. */
if (typeof window !== "undefined") {
    window.addEventListener("pagehide", () => {
        if (get(state).playing) void flushPosition();
    });
}

/** Lecture : un média retrouvé à l'ouverture se lance, un flux tombé en erreur est retenté, le reste reprend. */
function startPlaying() {
    const resume = get(state).media?.resume;
    if (resume) {
        resume();
        return;
    }
    const el = element();
    if (el.error) {
        retriedAt = null;
        reopen(get(time).position);
    } else el.play().catch(() => {});
}

// ─── Radios, podcasts et fichiers de l'appareil ───

function playMedia(media: Media) {
    retriedAt = null;
    startMedia(media);
}

function startMedia(media: Media, playing = true) {
    dropPreloaded();
    detachHls();
    if (media.kind !== "file") {
        releaseLocal();
        localFiles = [];
    }
    const el = element();
    offset = 0;
    resumeAt = null;
    pausedAt = null;
    startPosition(media.start ?? 0);
    rememberMedia(media);
    state.update((s) => ({ ...s, media, error: null, liveDelay: 0 }));
    time.set({ position: media.start ?? 0, duration: media.duration ?? 0 });
    announceMedia(media);
    if (media.hls) {
        const failed = () => void onError();
        attachHls(el, media.src, failed)
            .then((attached) => {
                if (attached === null) return;
                if (!attached) el.src = media.src;
                if (playing) play(el);
            })
            .catch(failed);
        return;
    }
    el.src = media.src;
    el.playbackRate = media.rate ?? 1;
    const { start } = media;
    if (start) onceLoaded(el, () => (el.currentTime = start));
    if (playing) play(el);
}

function announceMedia(media: Media) {
    announce({ title: media.title, artist: media.subtitle, image: media.image });
}

/** Le fichier `index` de la liste locale ; son nom sans extension sert de titre. */
function playLocal(index: number) {
    const file = localFiles[index];
    if (!file) return;
    releaseLocal();
    localIndex = index;
    localUrl = URL.createObjectURL(file);
    const folder = (file as File & { webkitRelativePath?: string }).webkitRelativePath?.split("/").slice(-2, -1)[0] ?? null;
    playMedia({
        kind: "file",
        title: file.name.replace(/\.[^.]+$/, ""),
        subtitle: folder || null,
        image: null,
        src: localUrl,
    });
}

/** Reprend la file enregistrée (sans lancer la lecture). */
async function restore() {
    const idle = () => get(state).queue.length === 0 && !get(state).media;
    if (!idle()) return;
    const saved = await loadSavedQueue();
    // Quelque chose a été lancé pendant la relecture : il garde la place
    if (!saved || !idle()) return;

    const track = saved.queue[saved.index];
    state.update((s) => ({ ...s, ...saved }));
    time.update((tm) => ({ ...tm, duration: track.duration ?? 0 }));
    element().src = streamUrl(track.id);
    announceTrack(track);
}

// ─── Erreurs du flux ───

// Un seul nouvel essai au même endroit : au-delà, l'erreur est réelle. La lecture a bien
// repris ? Une prochaine erreur (autre longue pause) en aura un aussi.
let retriedAt: number | null = null;
const RETRY_AGAIN_SECONDS = 10;

/** Rouvre le flux en cours à cette seconde, en lecture ou en pause. */
function reopen(position: number, playing = true) {
    const { media } = get(state);
    if (media) {
        startMedia(media.kind === "radio" ? media : { ...media, start: position }, playing);
        return;
    }
    const track = current();
    if (!track) return;
    const el = element();
    replaceStream(el, track.id, position);
    state.update((s) => ({ ...s, error: null }));
    if (playing) play(el);
}

/**
 * L'élément audio n'envoie que les cookies : après 15 minutes, l'access token
 * a expiré et le flux est refusé (401). On renouvelle la session puis on
 * reprend à la même position.
 */
async function onError() {
    const playing = () => get(state).media?.src ?? current()?.id;
    const { media } = get(state);
    const { position } = get(time);
    const what = playing();
    // Une file reprise à l'ouverture attend, en pause : elle ne part pas toute seule
    const wasPlaying = !!media?.hls || !element().paused;

    if (what && media?.kind !== "file" && retriedAt === null) {
        retriedAt = media?.kind === "radio" ? 0 : position;
        const renewed = await renewSession();
        // Autre chose a été lancé pendant le renouvellement
        if (playing() !== what) return;
        if (renewed) {
            reopen(position, wasPlaying);
            return;
        }
    }

    detachHls();
    element().pause();
    const message = media?.kind === "radio" ? "msg.station_injoignable" : media?.kind === "episode" ? "msg.episode_illisible" : "msg.lecture_impossible_de_ce_morceau";
    state.update((s) => ({ ...s, playing: false, buffering: false, error: get(t)(message) }));
}

// ─── Fin du morceau, suivant, précédent ───

function onEnded() {
    const s = get(state);
    // Minuteur « à la fin du morceau »
    const sleep = s.sleepAt === "track";

    if (s.media) {
        if (s.media.kind === "episode") {
            void sendJson(`/api/podcasts/episodes/${s.media.episodeId}/played`, "PUT", { on: true });
            rememberMedia(null);
        }
        // Fichiers de l'appareil : le suivant du dossier
        if (!sleep && s.media.kind === "file" && localIndex + 1 < localFiles.length) {
            playLocal(localIndex + 1);
            return;
        }
        state.update((st) => ({ ...st, playing: false }));
        // La file des épisodes lit la fin ici : le minuteur est encore posé, elle n'enchaîne pas
        time.update((tm) => ({ ...tm, position: 0 }));
        if (sleep) state.update((st) => ({ ...st, sleepAt: null }));
        return;
    }

    const track = current();
    if (track) finishListening(track);

    if (sleep) {
        state.update((st) => ({ ...st, sleepAt: null, playing: false }));
        return;
    }
    if (s.repeat === "one") {
        load(s.index);
        return;
    }
    next(true);
}

let sleepTimer: ReturnType<typeof setTimeout> | undefined;

/** Minuteur de veille : à l'heure dite, la lecture s'arrête. */
function checkSleep() {
    const at = get(state).sleepAt;
    if (typeof at !== "number" || Date.now() < at) return;
    element().pause();
    state.update((s) => ({ ...s, sleepAt: null }));
}

/** L'ordre de la file avant l'aléatoire, rendu en le quittant. */
let beforeShuffle: TrackListRow[] | null = null;

function nextIndex(s: PlayerState): number | null {
    if (s.queue.length === 0) return null;
    if (s.index + 1 < s.queue.length) return s.index + 1;
    return s.repeat === "all" ? 0 : null;
}

// ─── Lecture sans fin ───
// Le dernier titre de la file passe : des titres proches la prolongent, demandés pendant qu'il
// joue, à temps pour l'enchaînement. Une seule demande par titre : une suite retirée ne revient
// pas aussitôt.

const endless = { asked: null as string | null, pending: null as string | null, play: false };

function forgetEndless() {
    Object.assign(endless, { asked: null, pending: null, play: false });
}

/** Le titre en cours, quand l'option est active et que rien ne le suit. */
function lastOfQueue(): string | null {
    const s = get(state);
    const track = s.media ? null : s.queue[s.index];
    const wanted = settingsStore.get("endless_play") === "true" && s.repeat === "off" && s.index === s.queue.length - 1;
    return track && wanted ? `${s.index}|${track.path}` : null;
}

/** `ended` : la lecture est arrivée au bout, la suite se lance dès qu'elle arrive. */
async function extendQueue(ended = false) {
    const last = lastOfQueue();
    const s = get(state);
    if (!last || (!ended && (!s.playing || s.sleepAt === "track" || endless.asked === last))) return;
    if (ended) endless.play = true;
    if (endless.pending === last) return;
    Object.assign(endless, { asked: last, pending: last });
    const tracks = await moreLike(s.queue, s.libraryId);
    // Un autre titre lancé entre-temps
    if (endless.pending !== last) return;
    const resume = endless.play && !get(state).playing;
    Object.assign(endless, { pending: null, play: false });
    // File prolongée, option coupée ou répétition activée entre-temps
    if (!tracks.length || lastOfQueue() !== last) return;
    const at = get(state).queue.length;
    insert(tracks, at);
    if (resume) load(at);
}

/** Morceau suivant ; `auto` : fin naturelle (sans suivant, la lecture s'arrête). */
function next(auto = false) {
    // Fichiers de l'appareil : on avance dans leur liste
    if (get(state).media?.kind === "file") {
        if (localIndex + 1 < localFiles.length) playLocal(localIndex + 1);
        return;
    }
    const index = nextIndex(get(state));
    if (index !== null) {
        load(index);
    } else if (auto) {
        state.update((s) => ({ ...s, playing: false }));
        time.update((tm) => ({ ...tm, position: 0 }));
        void extendQueue(true);
    }
}

/** Précédent ; au-delà de 3 s, revient au début du morceau. */
function previous() {
    const s = get(state);
    const file = s.media?.kind === "file";
    const first = (file ? localIndex : s.index) <= 0;
    if (first || offset + element().currentTime > 3) player.seek(0);
    else if (file) playLocal(localIndex - 1);
    else load(s.index - 1);
}

/** Des titres entrent dans la file à la place `at` ; si rien n'était en cours, ils se lisent. */
function insert(tracks: TrackListRow[], at: number) {
    const s = get(state);
    const idle = s.queue.length === 0 && !s.media;
    state.update((st) => ({ ...st, queue: [...st.queue.slice(0, at), ...tracks, ...st.queue.slice(at)] }));
    dropPreloaded();
    if (idle) load(0);
    else persistQueue();
}

/** Dernier volume entendu : celui que rend la sourdine. */
let audible = get(state).volume || 0.8;

export const player = {
    subscribe: state.subscribe,
    playMedia,

    /** Prépare le flux d'un morceau sans le lire (clic simple pendant l'arrêt, 0.4). */
    preload(track: TrackListRow) {
        const s = get(state);
        if (s.playing || s.media || warmed?.id === track.id) return;
        dropWarmed();
        warmed = prepare(track);
    },

    /** Fichiers audio de cet appareil (Fichier, Dossier) : lus dans l'ordre, à partir de `index`. */
    playFiles(files: File[], index = 0) {
        const audioFiles = files
            .filter((f) => f.type.startsWith("audio/") || /\.(flac|mp3|m4a|aac|ogg|oga|opus|wav|wave|aiff?|webm)$/i.test(f.name))
            .sort((a, b) => ((a as File & { webkitRelativePath?: string }).webkitRelativePath || a.name).localeCompare(
                (b as File & { webkitRelativePath?: string }).webkitRelativePath || b.name, undefined, { numeric: true }));
        if (audioFiles.length === 0) return false;
        localFiles = audioFiles;
        playLocal(Math.min(index, audioFiles.length - 1));
        return true;
    },

    /** Arrêt : la lecture revient au début ; une radio ou un fichier de l'appareil rend la main à la file. */
    stop() {
        const el = element();
        el.pause();
        if (get(state).media) {
            detachHls();
            releaseLocal();
            localFiles = [];
            release(el);
        }
        const track = current();
        offset = 0;
        resumeAt = null;
        if (track) el.src = streamUrl(track.id);
        state.update((s) => ({ ...s, media: null, playing: false, liveDelay: 0 }));
        rememberMedia(null);
        time.set({ position: 0, duration: track?.duration ?? 0 });
        if (track) announceTrack(track);
        else announce(null);
    },

    /** Radio en retard après une pause : on reprend le flux en direct. */
    goLive() {
        const media = get(state).media;
        if (media?.kind !== "radio") return;
        playMedia(media);
    },

    /** Vitesse de l'épisode en cours, retenue pour son émission. */
    setRate(rate: number) {
        const media = get(state).media;
        if (media?.kind !== "episode") return;
        element().playbackRate = rate;
        state.update((s) => ({ ...s, media: s.media ? { ...s.media, rate } : null }));
        sendOrToast(`/api/podcasts/episodes/${media.episodeId}/speed`, "PUT", { speed: rate });
    },

    /** Au démarrage de l'application : la file laissée par ce profil. */
    restore,

    /** Un média retrouvé à l'ouverture, en pause devant la file : rien n'est chargé avant Lecture. */
    restoreMedia(media: Media) {
        const s = get(state);
        if (s.playing || s.media) return;
        release(element());
        offset = 0;
        alreadyRemembered(media);
        state.update((st) => ({ ...st, media, error: null, liveDelay: 0 }));
        time.set({ position: media.start ?? 0, duration: media.duration ?? 0 });
        announceMedia(media);
    },

    /** Arrête la lecture dans `minutes` (ou à la fin du morceau) ; `null` annule. */
    sleep(minutes: number | "track" | null) {
        clearTimeout(sleepTimer);
        // En pause, la position n'avance plus : sans cette minuterie, l'arrêt tomberait à la reprise, même le lendemain
        if (typeof minutes === "number") sleepTimer = setTimeout(checkSleep, minutes * 60_000 + 50);
        state.update((s) => ({
            ...s,
            sleepAt: minutes === null ? null : minutes === "track" ? "track" : Date.now() + minutes * 60_000,
        }));
    },

    /** Ces titres de la file changent de fichier (une autre qualité) ; celui en cours reprend à la même seconde. */
    swapFiles(files: Map<string, TrackListRow>) {
        const playing = get(state).media ? null : current();
        const swap = (x: TrackListRow) => files.get(x.path) ?? x;
        beforeShuffle = beforeShuffle?.map(swap) ?? null;
        state.update((s) => ({ ...s, queue: s.queue.map(swap) }));
        dropPreloaded();
        persistQueue();
        const next = playing && files.get(playing.path);
        if (!next) return;

        moveListening(playing.path, next.path);
        const el = element();
        const position = resumeAt?.src === el.src ? resumeAt.position : get(time).position;
        const on = !el.paused;
        retriedAt = null;
        replaceStream(el, next.id, position);
        time.set({ position, duration: next.duration ?? 0 });
        if (on) play(el);
        announceTrack(next);
    },

    /** Relit les fiches de ces fichiers (tags corrigés) et les remplace dans la file. */
    async refreshTracks(paths: string[]) {
        if (!paths.length) return;
        const { result } = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths });
        const fresh = new Map((result?.data ?? []).map((t) => [t.path, t]));
        if (!fresh.size) return;
        state.update((s) => ({ ...s, queue: s.queue.map((t) => (fresh.has(t.path) ? { ...fresh.get(t.path)!, favorite: t.favorite } : t)) }));
        persistQueue();
    },

    /**
     * Remplace la file par `tracks` et lit à partir de `index` ; `start` :
     * reprise à cette seconde (« Reprendre » de l'accueil), une fois le flux prêt.
     */
    playList(tracks: TrackListRow[], index: number, libraryId: number | null = null, start = 0) {
        // Aléatoire : le titre choisi d'abord, le reste mélangé
        const { shuffle } = get(state);
        beforeShuffle = shuffle ? [...tracks] : null;
        state.update((s) => ({ ...s, queue: shuffle ? shuffledQueue(tracks, index) : [...tracks], libraryId }));
        load(shuffle ? 0 : index);
        if (start > 0) {
            // Un élément préchargé a déjà sa durée : on s'y place tout de suite
            const el = element();
            if (el.readyState >= 1) player.seek(start);
            else onceLoaded(el, () => player.seek(start));
        }
    },

    /** Ajoute à la fin de la file (lance la lecture si rien n'était en cours : ni file, ni radio ou épisode). */
    enqueue(tracks: TrackListRow[]) {
        insert(tracks, get(state).queue.length);
    },

    /** Lit juste après le morceau en cours. */
    playNext(tracks: TrackListRow[]) {
        insert(tracks, get(state).index + 1);
    },

    jump(index: number) {
        load(index);
    },

    remove(index: number) {
        const s = get(state);
        if (index === s.index) return;
        state.update((st) => ({
            ...st,
            queue: st.queue.filter((_, i) => i !== index),
            index: index < st.index ? st.index - 1 : st.index,
        }));
        dropPreloaded();
        persistQueue();
    },

    /** Déplace un titre de la file (glisser-déposer) ; le titre en cours reste celui qui joue. */
    move(from: number, to: number) {
        if (from === to) return;
        state.update((s) => {
            const queue = [...s.queue];
            const [moved] = queue.splice(from, 1);
            if (!moved) return s;
            queue.splice(to, 0, moved);
            let index = s.index;
            if (from === s.index) index = to;
            else if (from < s.index && to >= s.index) index -= 1;
            else if (from > s.index && to <= s.index) index += 1;
            return { ...s, queue, index };
        });
        dropPreloaded();
        persistQueue();
    },

    /** Retire les titres qui suivent celui en cours. */
    clearUpcoming() {
        state.update((s) => ({ ...s, queue: s.queue.slice(0, s.index + 1) }));
        dropPreloaded();
        persistQueue();
    },

    /**
     * Ferme le morceau en pause (✕ de la ligne d'état, 0.4) : il quitte la file et le lecteur
     * redevient inactif ; les titres suivants restent en file.
     */
    closeTrack() {
        const s = get(state);
        if (s.playing || s.media || !current()) return;
        release(element());
        dropPreloaded();
        offset = 0;
        state.update((st) => ({ ...st, queue: st.queue.filter((_, i) => i !== st.index), index: -1, error: null }));
        time.set({ position: 0, duration: 0 });
        announce(null);
        persistQueue();
    },

    /** Vide la file ; une radio, un épisode ou un fichier de l'appareil continue. */
    clear() {
        beforeShuffle = null;
        dropPreloaded();
        const { media } = get(state);
        state.update((s) => ({ ...s, queue: [], index: -1 }));
        if (!media) {
            release(element());
            state.update((s) => ({ ...s, playing: false }));
            time.set({ position: 0, duration: 0 });
            announce(null);
        }
        void sendOrToast("/api/playback/queue", "DELETE");
    },

    /** Avant de changer de profil ou de compte : la lecture se tait et ce qui restait à enregistrer part. */
    async leave() {
        const el = audio;
        const saved = flushAll();
        // Détaché : ses derniers événements n'écriront plus rien
        audio = null;
        if (el) release(el);
        detachHls();
        dropPreloaded();
        dropWarmed();
        forgetEndless();
        state.update((s) => ({ ...s, playing: false }));
        await saved;
    },

    toggle() {
        const el = element();
        const s = get(state);
        if (!current() && !s.media) {
            // Une file sans titre en cours (radio arrêtée, titre fermé) : elle part du début
            if (s.queue.length) load(0);
            return;
        }
        if (el.paused) startPlaying();
        else el.pause();
    },

    next: () => next(),
    previous,

    seek(seconds: number) {
        const el = element();
        const target = Math.max(0, seconds);
        const local = target - offset;
        resumeAt = null;

        // Radio : pas de position ; épisode ou fichier de l'appareil : le navigateur s'y place
        const media = get(state).media;
        if (media) {
            if (media.resume) {
                if (media.kind === "radio") return;
                state.update((s) => ({ ...s, media: s.media ? { ...s.media, start: target } : null }));
                time.update((tm) => ({ ...tm, position: target }));
            } else if (media.kind !== "radio") el.currentTime = target;
            return;
        }

        if (target === 0 && offset === 0) {
            el.currentTime = 0;
            return;
        }

        // Dans la partie déjà reçue ou reprise par octets : on se place directement
        for (let i = 0; i < el.seekable.length; i++) {
            if (local >= el.seekable.start(i) && local <= el.seekable.end(i)) {
                el.currentTime = local;
                return;
            }
        }

        // Flux transcodé : le serveur le fait repartir de la position voulue
        const track = current();
        if (!track) return;
        const playing = !el.paused;
        offset = target;
        el.src = streamUrl(track.id, target || undefined);
        time.update((tm) => ({ ...tm, position: target }));
        if (playing) el.play().catch(() => {});
    },

    setVolume(volume: number) {
        const v = Math.min(1, Math.max(0, volume));
        if (v > 0) audible = v;
        element().volume = v;
        state.update((s) => ({ ...s, volume: v }));
        writeLocal(VOLUME_KEY, String(v));
    },

    /** Coupe le son, ou le rend au dernier volume entendu. */
    toggleMute() {
        player.setVolume(get(state).volume > 0 ? 0 : audible);
    },

    toggleShuffle() {
        state.update((s) => {
            const shuffle = !s.shuffle;
            const original = beforeShuffle;
            beforeShuffle = shuffle ? s.queue : null;
            if (shuffle) return { ...s, shuffle, queue: shuffledQueue(s.queue, s.index), index: Math.min(s.index, 0) };
            return original ? { ...s, shuffle, ...unshuffledQueue(original, s.queue, s.index) } : { ...s, shuffle };
        });
        dropPreloaded();
        persistQueue();
    },

    cycleRepeat() {
        state.update((s) => ({ ...s, repeat: s.repeat === "off" ? "all" : s.repeat === "all" ? "one" : "off" }));
        dropPreloaded();
        persistQueue();
    },
};
