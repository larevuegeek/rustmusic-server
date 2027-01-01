import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { renewSession } from "#lib/api/http.ts";
import { sendJson } from "#lib/api/json.ts";
import type { Media } from "#lib/stores/player/player.state.ts";
import type { TrackListRow } from "#lib/types/response/library.ts";

vi.mock("$app/navigation", () => ({ invalidate: vi.fn(async () => {}) }));
vi.mock("#lib/api/http.ts", () => ({ apiFetch: vi.fn(async () => new Response("{}")), renewSession: vi.fn(async () => true) }));
vi.mock("#lib/api/json.ts", () => ({ sendJson: vi.fn(async () => ({ result: { valid: true, data: null, errors: {} }, error: null })) }));

const hls = vi.hoisted(() => ({ attached: 0, destroyed: 0, loaded: Promise.resolve() as Promise<void>, fatal: () => {} }));
vi.mock("hls.js", async () => {
    class Hls {
        static Events = { ERROR: "error" };
        static isSupported = () => true;
        on(_event: string, handler: (e: string, data: { fatal: boolean }) => void) {
            hls.fatal = () => handler("error", { fatal: true });
        }
        loadSource() {}
        attachMedia() {
            hls.attached++;
        }
        destroy() {
            hls.destroyed++;
        }
    }
    return { default: Hls };
});

/** Un <audio> sans navigateur : ce que le lecteur lui demande, et les événements qu'on lui fait émettre. */
class FakeAudio extends EventTarget {
    static all: FakeAudio[] = [];
    url = "";
    currentTime = 0;
    duration = NaN;
    volume = 1;
    playbackRate = 1;
    preload = "";
    paused = true;
    readyState = 0;
    error: object | null = null;
    seekable = { length: 0, start: () => 0, end: () => 0 };

    constructor() {
        super();
        FakeAudio.all.push(this);
    }
    get src() {
        return this.url;
    }
    set src(value: string) {
        this.url = value;
        this.error = null;
        this.currentTime = 0;
        this.seekable = { length: 0, start: () => 0, end: () => 0 };
    }
    canPlayType = () => "";
    load() {}
    removeAttribute() {
        this.url = "";
    }
    async play() {
        this.paused = false;
        this.dispatchEvent(new Event("play"));
    }
    pause() {
        if (this.paused) return;
        this.paused = true;
        this.dispatchEvent(new Event("pause"));
    }
    /** Le flux est arrivé : on peut s'y placer partout. */
    ready(duration: number) {
        this.duration = duration;
        this.seekable = { length: 1, start: () => 0, end: () => duration };
        this.dispatchEvent(new Event("durationchange"));
        this.dispatchEvent(new Event("loadedmetadata"));
    }
    at(seconds: number) {
        this.currentTime = seconds;
        this.dispatchEvent(new Event("timeupdate"));
    }
    fail() {
        this.error = {};
        this.dispatchEvent(new Event("error"));
    }
    end() {
        this.paused = true;
        this.dispatchEvent(new Event("pause"));
        this.dispatchEvent(new Event("ended"));
    }
}

const track = (id: string, duration = 200) => ({ id, path: `/m/${id}.flac`, title: id, duration }) as TrackListRow;
const tracks = (prefix: string, n = 5) => Array.from({ length: n }, (_, i) => track(`${prefix}${i}`));
const episode: Media = { kind: "episode", title: "É", subtitle: null, image: null, src: "/episode", episodeId: 1, duration: 3600 };
const radio: Media = { kind: "radio", title: "FIP", subtitle: null, image: null, src: "/radio" };

const send = vi.mocked(sendJson);
const settle = () => new Promise<void>((done) => setTimeout(done));

let player: typeof import("#lib/stores/player/player.store.ts").player;
let playerTime: typeof import("#lib/stores/player/player.store.ts").playerTime;
/** L'élément qu'on entend : le seul en lecture. */
const heard = () => FakeAudio.all.filter((el) => !el.paused);
const sent = (url: string) => send.mock.calls.filter((c) => c[0] === url);

beforeEach(async () => {
    vi.resetModules();
    vi.useRealTimers();
    FakeAudio.all = [];
    Object.assign(hls, { attached: 0, destroyed: 0, fatal: () => {} });
    vi.stubGlobal("Audio", FakeAudio);
    send.mockClear();
    vi.mocked(renewSession).mockClear().mockResolvedValue(true);
    ({ player, playerTime } = await import("#lib/stores/player/player.store.ts"));
});

describe("lecture sans fin", () => {
    const url = "/api/playback/more-like";
    /** Répond à la demande de suite ; les autres appels restent muets. */
    const answers = (list: () => TrackListRow[] | Promise<TrackListRow[]>) =>
        send.mockImplementation(async (asked) => ({ result: { valid: true, data: asked === url ? await list() : null, errors: {} }, error: null }) as never);
    beforeEach(async () => {
        answers(() => tracks("z", 2));
        const { settingsStore } = await import("#lib/stores/settings/settings.store.ts");
        void settingsStore.set("endless_play", "true");
    });
    afterEach(() => send.mockImplementation(async () => ({ result: { valid: true, data: null, errors: {} }, error: null }) as never));
    const ids = () => get(player).queue.map((x) => x.id);

    it("le dernier titre qui joue prolonge la file, une seule fois", async () => {
        player.playList(tracks("a", 2), 0, 7);
        heard()[0].at(10);
        expect(sent(url)).toHaveLength(0);
        player.next();
        heard()[0].at(1);
        heard()[0].at(2);
        await settle();
        expect(ids()).toEqual(["a0", "a1", "z0", "z1"]);
        expect(sent(url).map((c) => c[2])).toEqual([{ paths: ["/m/a0.flac", "/m/a1.flac"], library_id: 7, limit: 20 }]);
        expect(get(player).index).toBe(1);
        player.clearUpcoming();
        heard()[0].at(3);
        await settle();
        expect(ids()).toEqual(["a0", "a1"]);
    });

    it("une suite arrivée après la fin se lance toute seule", async () => {
        let give = (_: TrackListRow[]) => {};
        answers(() => new Promise((done) => (give = done)));
        player.playList(tracks("a", 1), 0);
        heard()[0].at(1);
        heard()[0].end();
        expect(get(player).playing).toBe(false);
        give(tracks("z", 2));
        await settle();
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/z0"]);
        expect(sent(url)).toHaveLength(1);
    });

    it("une autre file lancée entre-temps garde la place", async () => {
        let give = (_: TrackListRow[]) => {};
        answers(() => new Promise((done) => (give = done)));
        player.playList(tracks("a", 1), 0);
        heard()[0].at(1);
        player.playList(tracks("b", 3), 0);
        give(tracks("z", 2));
        await settle();
        expect(ids()).toEqual(["b0", "b1", "b2"]);
    });

    it("option coupée, répétition ou arrêt à la fin du morceau : rien ne s'ajoute", async () => {
        const { settingsStore } = await import("#lib/stores/settings/settings.store.ts");
        player.playList(tracks("a", 1), 0);
        player.sleep("track");
        heard()[0].at(1);
        player.sleep(null);
        player.cycleRepeat();
        heard()[0].at(2);
        player.cycleRepeat();
        player.cycleRepeat();
        void settingsStore.set("endless_play", "false");
        heard()[0].at(3);
        heard()[0].end();
        await settle();
        expect(sent(url)).toHaveLength(0);
        expect(get(player)).toMatchObject({ index: 0, playing: false });
    });

    it("rien de proche : la lecture s'arrête", async () => {
        answers(() => []);
        player.playList(tracks("a", 1), 0);
        heard()[0].end();
        await settle();
        expect(get(player)).toMatchObject({ index: 0, playing: false });
    });
});

describe("morceau suivant préparé d'avance", () => {
    it("une autre file ne joue pas le morceau préparé pour l'ancienne", () => {
        player.playList(tracks("a"), 3);
        heard()[0].at(195);
        expect(FakeAudio.all.at(-1)?.src).toBe("/api/stream/a4");
        player.playList(tracks("b"), 4);
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/b4"]);
    });

    it("la répétition coupée pendant la préparation : la file s'arrête à la fin", () => {
        player.cycleRepeat();
        player.playList(tracks("a", 2), 1);
        heard()[0].at(195);
        player.cycleRepeat();
        player.cycleRepeat();
        heard()[0].end();
        expect(get(player)).toMatchObject({ index: 1, playing: false });
    });

    it("un titre ajouté pendant la préparation du premier (répétition) n'est pas sauté", () => {
        player.cycleRepeat();
        player.playList(tracks("a", 2), 1);
        heard()[0].at(195);
        player.enqueue([track("c")]);
        heard()[0].end();
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/c"]);
    });

    it("un flux préparé puis refusé (session expirée) n'est pas repris", () => {
        player.preload(track("a0"));
        const warmed = FakeAudio.all[0];
        warmed.fail();
        player.playList(tracks("a"), 0);
        expect(heard()).not.toContain(warmed);
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/a0"]);
    });
});

describe("changement de média pendant un chargement", () => {
    it("la reprise d'un épisode ne s'applique pas au morceau lancé après", () => {
        player.playMedia({ ...episode, start: 1800 });
        player.playList([track("a", 200)], 0);
        heard()[0].ready(200);
        expect(heard()[0].currentTime).toBe(0);
    });

    it("une radio HLS dont le lecteur arrive trop tard ne prend pas la place du morceau", async () => {
        player.playMedia({ ...radio, hls: true });
        player.playList(tracks("a"), 0);
        await settle();
        expect(hls.attached).toBe(0);
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/a0"]);
    });

    it("une station HLS morte finit par le dire", async () => {
        player.playMedia({ ...radio, hls: true });
        await settle();
        expect(hls.attached).toBe(1);
        hls.fatal();
        await settle();
        hls.fatal();
        await settle();
        expect(get(player)).toMatchObject({ playing: false, error: expect.any(String) });
        expect(hls.destroyed).toBe(2);
    });
});

describe("session expirée", () => {
    it("un épisode reprend à la même seconde, à chaque longue pause", async () => {
        player.playMedia(episode);
        const el = heard()[0];
        for (const position of [600, 1200]) {
            el.ready(3600);
            el.at(position);
            el.fail();
            await settle();
            el.ready(3600);
            expect(el.currentTime).toBe(position);
            el.at(position + 30);
        }
        expect(renewSession).toHaveBeenCalledTimes(2);
        expect(get(player).error).toBeNull();
    });

    it("un fichier abîmé n'est retenté qu'une fois", async () => {
        player.playList(tracks("a"), 0);
        const el = heard()[0];
        el.ready(200);
        el.at(100);
        el.fail();
        await settle();
        el.fail();
        await settle();
        expect(renewSession).toHaveBeenCalledTimes(1);
        expect(get(player)).toMatchObject({ playing: false, error: expect.any(String) });
    });

    it("le titre changé pendant le renouvellement reste celui qu'on entend", async () => {
        let accept: (ok: boolean) => void = () => {};
        vi.mocked(renewSession).mockReturnValueOnce(new Promise((done) => (accept = done)));
        player.playList(tracks("a"), 0);
        heard()[0].fail();
        player.jump(1);
        accept(true);
        await settle();
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/a1"]);
    });

    it("la file reprise à l'ouverture ne se lance pas toute seule", async () => {
        restoreFrom(["a0"], 0);
        await player.restore();
        FakeAudio.all[0].fail();
        await settle();
        expect(heard()).toEqual([]);
    });
});

/** Le serveur garde ces chemins ; `gone` : ceux qui ont disparu depuis. */
function restoreFrom(ids: string[], currentIndex: number, gone: string[] = []) {
    send.mockImplementation((async (url: string, _method: string, body: { paths: string[] }) => {
        const data =
            url === "/api/playback/queue"
                ? { currentIndex, isShuffled: false, repeatMode: "off", tracks: ids.map((id) => ({ path: track(id).path })) }
                : url === "/api/playback/tracks"
                  ? body.paths.slice(0, 2000).map((p) => track(p.slice(3, -5))).filter((x) => !gone.includes(x.id))
                  : null;
        return { result: { valid: true, data, errors: {} }, error: null };
    }) as never);
}

describe("file retrouvée à l'ouverture", () => {
    it("des fichiers disparus avant le titre en cours : c'est bien lui qui revient", async () => {
        restoreFrom(["a0", "a1", "a2", "a3"], 2, ["a0", "a1"]);
        await player.restore();
        expect(get(player).queue[get(player).index].id).toBe("a2");
    });

    it("une file de plus de 2000 titres revient entière", async () => {
        restoreFrom(Array.from({ length: 4500 }, (_, i) => `t${i}`), 3000);
        await player.restore();
        expect(get(player).queue).toHaveLength(4500);
        expect(get(player).queue[get(player).index].id).toBe("t3000");
    });

    it("un album lancé pendant la relecture garde la place", async () => {
        restoreFrom(["a0", "a1"], 0);
        const restored = player.restore();
        player.playList(tracks("b"), 0);
        await restored;
        expect(get(player).queue[0].id).toBe("b0");
    });
});

describe("file, radio et épisode", () => {
    it("ajouter à une file vide pendant une radio ne la coupe pas", () => {
        player.playMedia(radio);
        player.enqueue(tracks("a"));
        expect(get(player).media?.title).toBe("FIP");
        expect(heard().map((el) => el.src)).toEqual(["/radio"]);
        player.stop();
        player.toggle();
        expect(heard().map((el) => el.src)).toEqual(["/api/stream/a0"]);
    });

    it("« Lire ensuite » sans rien en cours lance le morceau", () => {
        player.playNext(tracks("a", 2));
        expect(get(player)).toMatchObject({ index: 0, playing: true });
    });

    it("vider la file laisse la radio jouer", () => {
        player.playList(tracks("a"), 0);
        player.playMedia(radio);
        player.clear();
        expect(get(player)).toMatchObject({ queue: [], playing: true });
        expect(heard().map((el) => el.src)).toEqual(["/radio"]);
    });

    it("une durée fausse de la bibliothèque est corrigée pendant la lecture", async () => {
        const before = send.getMockImplementation()!;
        send.mockImplementation(async (url) => ({
            result: { valid: true, data: url === "/api/playback/recent" ? { duration: 10_800 } : null, errors: {} },
            error: null,
        }) as never);
        player.playList([track("set", 1), track("b")], 0);
        const [el] = heard();
        el.ready(10_799);
        await settle();
        expect(get(playerTime).duration).toBe(10_800);
        player.seek(5400);
        expect(el.currentTime).toBe(5400);
        expect(heard()).toEqual([el]);
        send.mockImplementation(before);
    });

    it("la durée du fichier d'un épisode l'emporte sur celle de son flux", () => {
        player.playMedia(episode);
        heard()[0].ready(3300);
        expect(get(playerTime).duration).toBe(3300);
    });
});

describe("commandes", () => {
    it("« Précédent » sur un flux transcodé repart du vrai début", () => {
        player.playList(tracks("a"), 1);
        player.seek(120);
        expect(heard()[0].src).toBe("/api/stream/a1?start=120.00");
        player.previous();
        expect(get(player).index).toBe(1);
        expect(heard()[0].src).toBe("/api/stream/a1");
        expect(get(playerTime).position).toBe(0);
    });

    it("la sourdine rend le dernier volume entendu, quel que soit le bouton", () => {
        player.setVolume(0.2);
        player.toggleMute();
        expect(get(player).volume).toBe(0);
        player.toggleMute();
        expect(get(player).volume).toBe(0.2);
        player.toggleMute();
        player.setVolume(0.6);
        player.toggleMute();
        expect(get(player).volume).toBe(0);
    });

    it("le minuteur échu pendant une pause n'arrête pas la reprise", () => {
        vi.useFakeTimers();
        player.playList(tracks("a"), 0);
        player.sleep(15);
        player.toggle();
        vi.advanceTimersByTime(20 * 60_000);
        expect(get(player).sleepAt).toBeNull();
        player.toggle();
        heard()[0].at(10);
        expect(get(player).playing).toBe(true);
    });

    it("« à la fin du morceau » vaut aussi pour un épisode", () => {
        player.playMedia(episode);
        player.sleep("track");
        heard()[0].end();
        expect(get(player)).toMatchObject({ playing: false, sleepAt: null });
    });

    it("changer de profil enregistre la file en attente et se tait", async () => {
        player.playList(tracks("a"), 0);
        await player.leave();
        expect(heard()).toEqual([]);
        expect(sent("/api/playback/queue")).toHaveLength(1);
    });
});
