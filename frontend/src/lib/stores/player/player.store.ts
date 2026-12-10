import { t } from "$lib/i18n/i18n";
import { get } from "svelte/store";
import { invalidate } from "$app/navigation";

import { apiFetch } from "$lib/api/http";
import { sendJson } from "$lib/api/json";
import { sendOrToast, toastFailure } from "$lib/api/notify";
import { settingsStore } from "$lib/stores/settings/settings.store";
import { currentTrack, state, time, VOLUME_KEY, type Media, type PlayerState } from "$lib/stores/player/player.state";
import { streamUrl } from "$lib/stores/player/stream";
import type { TrackListRow } from "$lib/types/response/library";
import { coverUrl } from "$lib/utils/cover";
import { playCountAt, scrobbleAt } from "$lib/utils/listen";

export { lossyBitrate } from "$lib/stores/player/stream";
export { currentTrack };
export type { CurrentTrack, Media, PlayerState, PlayerTime, RepeatMode } from "$lib/stores/player/player.state";

/** Position et durée de ce qui joue : à part, elles changent plusieurs fois par seconde. */
export const playerTime = { subscribe: time.subscribe };

// Le lecteur du navigateur : un élément <audio> alimenté par
// GET /api/stream/{track_id} (le serveur envoie le fichier tel quel quand le
// navigateur sait le lire, sinon le transcode en FLAC). File d'attente,
// aléatoire, répétition, et contrôles média du système (Media Session).

let audio: HTMLAudioElement | null = null;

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

// Enchaînement : le morceau suivant est chargé dans un second élément les
// dernières secondes du morceau en cours, puis prend la relève dès la fin
// (ni attente réseau, ni début de décodage entre les deux).
let preloaded: { index: number; el: HTMLAudioElement } | null = null;
const PRELOAD_SECONDS = 20;

/** L'élément audio, créé au premier usage (navigateur uniquement). */
function element(): HTMLAudioElement {
    if (audio) return audio;
    audio = createElement();
    setupMediaSession();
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
        const position = offset + el.currentTime;
        time.update((tm) => ({ ...tm, position }));
        if (get(state).media) saveEpisodePosition(position);
        else {
            savePosition(position);
            countPlay(position);
            scrobble(position);
            preloadNext(position);
        }
        checkSleep();
    }));
    el.addEventListener("durationchange", live(() => {
        // Un flux transcodé annonce sa durée restante : la durée connue de la fiche fait foi
        const known = get(state).media ? (get(state).media?.duration ?? 0) : (current()?.duration ?? 0);
        const reported = Number.isFinite(el.duration) ? offset + el.duration : 0;
        time.update((tm) => ({ ...tm, duration: known || reported }));
    }));
    // Une radio reprise après une pause repart de ce qu'elle avait gardé : le retard s'accumule
    el.addEventListener("play", live(() => {
        const behind = pausedAt !== null && get(state).media?.kind === "radio" ? (Date.now() - pausedAt) / 1000 : 0;
        pausedAt = null;
        state.update((s) => ({ ...s, playing: true, liveDelay: s.liveDelay + behind }));
    }));
    el.addEventListener("pause", live(() => {
        if (get(state).media?.kind === "radio") pausedAt = Date.now();
        state.update((s) => ({ ...s, playing: false, buffering: false }));
    }));
    el.addEventListener("waiting", live(() => state.update((s) => ({ ...s, buffering: true }))));
    el.addEventListener("playing", live(() => state.update((s) => ({ ...s, buffering: false }))));
    el.addEventListener("ended", live(onEnded));
    el.addEventListener("error", live(onError));
    return el;
}

/** Les dernières secondes d'un morceau : le suivant se charge à côté. */
function preloadNext(position: number) {
    const s = get(state);
    if (settingsStore.get("gapless") === "false") return;
    if (s.repeat === "one" || s.sleepAt === "track" || get(time).duration - position > PRELOAD_SECONDS) return;
    const index = preloaded?.index ?? nextIndex(s);
    if (index === null || preloaded) return;
    const track = s.queue[index];
    if (!track) return;
    const el = createElement();
    el.src = streamUrl(track.id);
    el.load();
    preloaded = { index, el };
}

// Morceau cliqué une fois pendant l'arrêt (0.4) : son flux se prépare, le double-clic part sans attente.
let warmed: { id: string; el: HTMLAudioElement } | null = null;

function dropWarmed() {
    if (!warmed) return;
    warmed.el.removeAttribute("src");
    warmed.el.load();
    warmed = null;
}

function dropPreloaded() {
    if (!preloaded) return;
    preloaded.el.removeAttribute("src");
    preloaded.el.load();
    preloaded = null;
}

function current(): TrackListRow | null {
    const s = get(state);
    return s.queue[s.index] ?? null;
}

function load(index: number, autoplay = true) {
    const s = get(state);
    const track = s.queue[index];
    if (!track) return;

    // Le suivant préchargé prend la relève ; sinon l'élément en cours change de source
    detachHls();
    releaseLocal();
    localFiles = [];
    let el = element();
    if (preloaded?.index === index || warmed?.id === track.id) {
        const previous = el;
        audio = el = preloaded?.index === index ? preloaded.el : warmed!.el;
        if (preloaded?.index === index) preloaded = null;
        else warmed = null;
        dropPreloaded();
        previous.pause();
        previous.removeAttribute("src");
        previous.load();
    } else {
        dropPreloaded();
        el.src = streamUrl(track.id);
    }
    dropWarmed();
    offset = 0;
    retried = false;
    state.update((st) => ({ ...st, media: null, index, error: null }));
    time.set({ position: 0, duration: track.duration ?? 0 });
    el.playbackRate = 1;
    el.volume = get(state).volume;
    scrobbleStart = { path: track.path, at: Math.floor(Date.now() / 1000), done: false };
    playCounted = { path: track.path, done: false };
    sendJson("/api/scrobble/now-playing", "POST", { path: track.path });

    if (autoplay) {
        el.play().catch(() => state.update((st) => ({ ...st, playing: false })));
    }

    updateMediaMetadata(track);
    sendJson("/api/playback/recent", "POST", { path: track.path });
    persistQueue();
}

// ─── Compteur d'écoutes ───
// Le morceau compte dès le seuil choisi (« Compter un morceau comme écouté », Lecture),
// même passé ensuite ; sans durée connue, à la fin. Une fois par lecture du morceau.

let playCounted: { path: string; done: boolean } | null = null;

function countPlay(position: number) {
    const track = current();
    if (!track || !playCounted || playCounted.done || playCounted.path !== track.path) return;
    const requis = playCountAt(track.duration ?? 0, settingsStore.get("listen_threshold"));
    if (requis !== null && position >= requis) markPlayed(track.path);
}

function markPlayed(path: string) {
    if (playCounted?.path === path) playCounted.done = true;
    // Les statistiques ouvertes (« les plus écoutés », total) se relisent.
    void sendJson("/api/libraries/played", "POST", { path }).then(({ result }) => {
        if (result?.valid) void invalidate("app:stats");
    });
}

// ─── Suivi d'écoute (ListenBrainz, Last.fm) ───
// Leur règle à eux : la moitié du morceau, ou 4 minutes (le réglage du compteur n'y change rien).

let scrobbleStart: { path: string; at: number; done: boolean } | null = null;

function scrobble(position: number) {
    const track = current();
    if (!track || !scrobbleStart || scrobbleStart.done || scrobbleStart.path !== track.path) return;
    const requis = scrobbleAt(track.duration ?? 0);
    if (requis === null || position < requis) return;
    scrobbleStart.done = true;
    sendJson("/api/scrobble/listen", "POST", { path: track.path, listened_at: scrobbleStart.at });
}

// ─── Radios et podcasts ───

let lastEpisodePosition = 0;

function saveEpisodePosition(position: number) {
    const media = get(state).media;
    if (media?.kind !== "episode" || Math.abs(position - lastEpisodePosition) < 15) return;
    lastEpisodePosition = position;
    sendJson(`/api/podcasts/episodes/${media.episodeId}/position`, "PUT", { position });
}

// Lecteur hls.js attaché à l'élément audio (radio HLS), chargé à la demande
let hls: { destroy(): void } | null = null;

function detachHls() {
    hls?.destroy();
    hls = null;
}

async function attachHls(el: HTMLAudioElement, src: string): Promise<boolean> {
    if (el.canPlayType("application/vnd.apple.mpegurl")) return false;
    const { default: Hls } = await import("hls.js");
    if (!Hls.isSupported()) return false;
    const player = new Hls();
    player.loadSource(src);
    player.attachMedia(el);
    hls = player;
    return true;
}

function playMedia(media: Media) {
    dropPreloaded();
    detachHls();
    if (media.kind !== "file") {
        releaseLocal();
        localFiles = [];
    }
    const el = element();
    offset = 0;
    retried = false;
    pausedAt = null;
    lastEpisodePosition = media.start ?? 0;
    state.update((s) => ({ ...s, media, error: null, liveDelay: 0 }));
    time.set({ position: media.start ?? 0, duration: media.duration ?? 0 });
    if (media.hls) {
        attachHls(el, media.src).then((attached) => {
            if (!attached) el.src = media.src;
            el.play().catch(() => state.update((s) => ({ ...s, playing: false })));
        });
        return;
    }
    el.src = media.src;
    el.playbackRate = media.rate ?? 1;
    if (media.start) {
        el.addEventListener("loadedmetadata", () => (el.currentTime = media.start ?? 0), { once: true });
    }
    el.play().catch(() => state.update((s) => ({ ...s, playing: false })));

    if ("mediaSession" in navigator) {
        navigator.mediaSession.metadata = new MediaMetadata({
            title: media.title,
            artist: media.subtitle ?? "",
            artwork: media.image ? [{ src: media.image, sizes: "300x300" }] : [],
        });
    }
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

// ─── Synchronisation avec le serveur ───
// La file du profil est gardée par le serveur : un autre appareil (ou un
// rechargement de la page) la retrouve. Enregistrée une seconde après le
// dernier changement ; la position du morceau toutes les 15 secondes.

let persistTimer: ReturnType<typeof setTimeout> | null = null;
let lastPosition = 0;

function persistQueue() {
    if (persistTimer) clearTimeout(persistTimer);
    persistTimer = setTimeout(() => {
        const s = get(state);
        sendJson("/api/playback/queue", "PUT", {
            currentIndex: Math.max(0, s.index),
            isShuffled: s.shuffle,
            repeatMode: s.repeat,
            tracks: s.queue.map((t) => ({
                queueId: "",
                profilId: 0,
                position: 0,
                path: t.path,
                title: t.title,
                artist: t.artist,
                duration: t.duration,
                cover: t.thumbnail_path,
            })),
        });
    }, 1000);
}

function savePosition(position: number) {
    const track = current();
    if (!track || Math.abs(position - lastPosition) < 15) return;
    lastPosition = position;
    sendJson("/api/playback/position", "PUT", { path: track.path, position, duration: track.duration });
}

/** Reprend la file enregistrée (sans lancer la lecture). */
async function restore() {
    type QueueState = { currentIndex: number; isShuffled: boolean; repeatMode: string; tracks: { path: string }[] };
    const { result } = await sendJson<QueueState>("/api/playback/queue");
    const saved = result?.data;
    if (!saved || saved.tracks.length === 0 || get(state).queue.length > 0) return;

    const rows = await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths: saved.tracks.map((t) => t.path) });
    const byPath = new Map((rows.result?.data ?? []).map((t) => [t.path, t]));
    const queue = saved.tracks.map((t) => byPath.get(t.path)).filter((t): t is TrackListRow => !!t);
    if (queue.length === 0) return;

    const index = Math.min(Math.max(0, saved.currentIndex), queue.length - 1);
    state.update((s) => ({
        ...s,
        queue,
        index,
        shuffle: saved.isShuffled,
        repeat: (["off", "all", "one"].includes(saved.repeatMode) ? saved.repeatMode : "off") as PlayerState["repeat"],
    }));
    time.update((tm) => ({ ...tm, duration: queue[index].duration ?? 0 }));
    element().src = streamUrl(queue[index].id);
    updateMediaMetadata(queue[index]);
}

// Une seule reprise par morceau : au-delà, l'erreur est réelle
let retried = false;

/**
 * L'élément audio n'envoie que les cookies : après 15 minutes, l'access token
 * a expiré et le flux est refusé (401). On renouvelle la session puis on
 * reprend à la même position.
 */
async function onError() {
    const track = current();
    const position = get(time).position;
    const media = get(state).media;

    if (media) {
        const message = media.kind === "radio" ? "msg.station_injoignable" : media.kind === "file" ? "msg.lecture_impossible_de_ce_morceau" : "msg.episode_illisible";
        state.update((s) => ({ ...s, playing: false, error: get(t)(message) }));
        return;
    }

    if (track && !retried) {
        retried = true;
        const renewed = await apiFetch("/api/auth/refresh", { method: "POST" }).then((r) => r.ok).catch(() => false);

        if (renewed) {
            const el = element();
            offset = 0;
            el.src = streamUrl(track.id);
            el.addEventListener("loadedmetadata", () => player.seek(position), { once: true });
            el.play().catch(() => {});
            return;
        }
    }

    state.update((s) => ({ ...s, playing: false, error: get(t)("msg.lecture_impossible_de_ce_morceau") }));
}

/** Écoute complète : compteur et date d'écoute (comme en 0.5). */
function onEnded() {
    const media = get(state).media;
    if (media) {
        if (media.kind === "episode") sendJson(`/api/podcasts/episodes/${media.episodeId}/played`, "PUT", { on: true });
        // Fichiers de l'appareil : le suivant du dossier
        if (media.kind === "file" && localIndex + 1 < localFiles.length) {
            playLocal(localIndex + 1);
            return;
        }
        state.update((s) => ({ ...s, playing: false }));
        time.update((tm) => ({ ...tm, position: 0 }));
        return;
    }

    // Pas encore compté (durée inconnue…) : il l'est à la fin.
    const track = current();
    if (track && !(playCounted?.path === track.path && playCounted.done)) {
        markPlayed(track.path);
    }

    const s = get(state);

    // Minuteur « à la fin du morceau »
    if (s.sleepAt === "track") {
        state.update((st) => ({ ...st, sleepAt: null, playing: false }));
        return;
    }

    if (s.repeat === "one") {
        load(s.index);
        return;
    }
    next(true);
}

/** Minuteur de veille : à l'heure dite, la lecture s'arrête. */
function checkSleep() {
    const at = get(state).sleepAt;
    if (typeof at === "number" && Date.now() >= at) {
        element().pause();
        state.update((s) => ({ ...s, sleepAt: null }));
    }
}

function nextIndex(s: PlayerState): number | null {
    if (s.queue.length === 0) return null;
    if (s.shuffle && s.queue.length > 1) {
        let candidate = s.index;
        while (candidate === s.index) candidate = Math.floor(Math.random() * s.queue.length);
        return candidate;
    }
    if (s.index + 1 < s.queue.length) return s.index + 1;
    return s.repeat === "all" ? 0 : null;
}

/** Morceau suivant ; `auto` : fin naturelle (sans suivant, la lecture s'arrête). */
function next(auto = false) {
    // Fichiers de l'appareil : on avance dans leur liste
    if (get(state).media?.kind === "file") {
        if (localIndex + 1 < localFiles.length) playLocal(localIndex + 1);
        return;
    }
    // En aléatoire, le suivant tiré au préchargement reste le suivant
    const index = auto && preloaded ? preloaded.index : nextIndex(get(state));
    if (index === null) {
        if (auto) {
            state.update((s) => ({ ...s, playing: false }));
            time.update((tm) => ({ ...tm, position: 0 }));
        }
        return;
    }
    load(index);
}

/** Précédent ; au-delà de 3 s, revient au début du morceau. */
function previous() {
    const s = get(state);
    const el = element();
    if (s.media?.kind === "file") {
        if (el.currentTime > 3 || localIndex === 0) el.currentTime = 0;
        else playLocal(localIndex - 1);
        return;
    }
    if (el.currentTime > 3 || s.index <= 0) {
        el.currentTime = 0;
        return;
    }
    load(s.index - 1);
}

// Commandes multimédia du système (réglage Général) : coupées, l'onglet ne s'annonce plus.
const mediaSessionOn = () => settingsStore.get("system_media_controls") !== "false";

function setupMediaSession() {
    if (!("mediaSession" in navigator)) return;

    const session = navigator.mediaSession;
    if (!mediaSessionOn()) {
        for (const action of ["play", "pause", "nexttrack", "previoustrack", "seekto"] as MediaSessionAction[]) session.setActionHandler(action, null);
        session.metadata = null;
        return;
    }
    session.setActionHandler("play", () => element().play());
    session.setActionHandler("pause", () => element().pause());
    session.setActionHandler("nexttrack", () => next());
    session.setActionHandler("previoustrack", () => previous());
    session.setActionHandler("seekto", (details) => {
        if (details.seekTime !== undefined) element().currentTime = details.seekTime;
    });
}

function updateMediaMetadata(track: TrackListRow) {
    if (!("mediaSession" in navigator) || !mediaSessionOn()) return;

    const cover = coverUrl(track.thumbnail_path);
    const artwork = cover ? [{ src: cover, sizes: "300x300", type: "image/jpeg" }] : [];

    navigator.mediaSession.metadata = new MediaMetadata({
        title: track.title,
        artist: track.artist ?? "",
        album: track.album ?? "",
        artwork,
    });
}

let dernierMediaSession: boolean | null = null;
settingsStore.subscribe((s) => {
    const on = s.system_media_controls !== "false";
    if (on === dernierMediaSession) return;
    dernierMediaSession = on;
    if (!audio) return;
    setupMediaSession();
    const track = current();
    if (on && track) updateMediaMetadata(track);
});

export const player = {
    subscribe: state.subscribe,
    playMedia,

    /** Prépare le flux d'un morceau sans le lire (clic simple pendant l'arrêt, 0.4). */
    preload(track: TrackListRow) {
        const s = get(state);
        if (s.playing || s.media || warmed?.id === track.id) return;
        dropWarmed();
        const el = createElement();
        el.src = streamUrl(track.id);
        el.load();
        warmed = { id: track.id, el };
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
        const s = get(state);
        if (s.media) {
            detachHls();
            releaseLocal();
            localFiles = [];
            el.removeAttribute("src");
            el.load();
        }
        const track = current();
        offset = 0;
        if (track) el.src = streamUrl(track.id);
        state.update((st) => ({ ...st, media: null, playing: false, liveDelay: 0 }));
        time.set({ position: 0, duration: track?.duration ?? 0 });
        if (track) updateMediaMetadata(track);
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

    /** Arrête la lecture dans `minutes` (ou à la fin du morceau) ; `null` annule. */
    sleep(minutes: number | "track" | null) {
        state.update((s) => ({
            ...s,
            sleepAt: minutes === null ? null : minutes === "track" ? "track" : Date.now() + minutes * 60_000,
        }));
    },

    /** Le morceau en cours devient aimé ou non (titres aimés du profil). */
    async toggleLike(track: TrackListRow) {
        const liked = !track.favorite;
        const outcome = await sendJson(liked ? "/api/playlists/liked" : "/api/playlists/liked/remove", "POST", { path: track.path });
        if (!toastFailure(outcome)) return;
        state.update((s) => ({
            ...s,
            queue: s.queue.map((t) => (t.path === track.path ? { ...t, favorite: liked } : t)),
        }));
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
        state.update((s) => ({ ...s, queue: [...tracks], libraryId }));
        load(index);
        if (start > 0) {
            // Un élément préchargé a déjà sa durée : on s'y place tout de suite
            const el = element();
            if (el.readyState >= 1) player.seek(start);
            else el.addEventListener("loadedmetadata", () => player.seek(start), { once: true });
        }
    },

    /** Ajoute à la fin de la file (lance la lecture si elle était vide). */
    enqueue(tracks: TrackListRow[]) {
        const empty = get(state).queue.length === 0;
        state.update((s) => ({ ...s, queue: [...s.queue, ...tracks] }));
        if (empty) load(0);
        else persistQueue();
    },

    /** Lit juste après le morceau en cours. */
    playNext(tracks: TrackListRow[]) {
        state.update((s) => {
            const queue = [...s.queue];
            queue.splice(s.index + 1, 0, ...tracks);
            return { ...s, queue };
        });
        persistQueue();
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
        const el = element();
        el.pause();
        el.removeAttribute("src");
        el.load();
        dropPreloaded();
        offset = 0;
        state.update((st) => ({ ...st, queue: st.queue.filter((_, i) => i !== st.index), index: -1, error: null }));
        time.set({ position: 0, duration: 0 });
        if ("mediaSession" in navigator) navigator.mediaSession.metadata = null;
        persistQueue();
    },

    clear() {
        element().pause();
        element().removeAttribute("src");
        dropPreloaded();
        state.update((s) => ({ ...s, queue: [], index: -1, playing: false }));
        time.set({ position: 0, duration: 0 });
        sendOrToast("/api/playback/queue", "DELETE");
    },

    toggle() {
        const el = element();
        if (!current() && !get(state).media) return;
        if (el.paused) el.play().catch(() => {});
        else el.pause();
    },

    next: () => next(),
    previous,

    seek(seconds: number) {
        const el = element();
        const target = Math.max(0, seconds);
        const local = target - offset;

        // Radio : pas de position ; épisode ou fichier de l'appareil : le navigateur s'y place
        const media = get(state).media;
        if (media) {
            if (media.kind !== "radio") el.currentTime = target;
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
        el.src = streamUrl(track.id, target);
        time.update((tm) => ({ ...tm, position: target }));
        if (playing) el.play().catch(() => {});
    },

    setVolume(volume: number) {
        const v = Math.min(1, Math.max(0, volume));
        element().volume = v;
        state.update((s) => ({ ...s, volume: v }));
        try {
            localStorage.setItem(VOLUME_KEY, String(v));
        } catch {
            // stockage indisponible
        }
    },

    toggleShuffle() {
        state.update((s) => ({ ...s, shuffle: !s.shuffle }));
        persistQueue();
    },

    cycleRepeat() {
        state.update((s) => ({ ...s, repeat: s.repeat === "off" ? "all" : s.repeat === "all" ? "one" : "off" }));
        persistQueue();
    },
};
