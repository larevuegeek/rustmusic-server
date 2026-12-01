import { get } from "svelte/store";
import { afterEach, describe, expect, it } from "vitest";

import { currentTrack, state, time, type CurrentTrack, type Media } from "$lib/stores/player/player.state";
import type { TrackListRow } from "$lib/types/response/library";

const track = (id: string, path = `/music/${id}.flac`) => ({ id, path }) as TrackListRow;
const radio: Media = { kind: "radio", title: "FIP", subtitle: null, image: null, src: "https://example.org/fip" };

const initial = get(state);

/** Abonné à `currentTrack` : chaque valeur reçue, la première (abonnement) comprise. */
function watch() {
    const seen: CurrentTrack[] = [];
    const stop = currentTrack.subscribe((value) => seen.push(value));
    return { seen, stop };
}

afterEach(() => {
    state.set(initial);
    time.set({ position: 0, duration: 0 });
});

describe("currentTrack", () => {
    it("rien en cours au départ", () => {
        expect(get(currentTrack)).toEqual({ id: null, path: null, playing: false });
    });

    it("suit le morceau de la file et l'état lecture/pause", () => {
        const { seen, stop } = watch();

        state.update((s) => ({ ...s, queue: [track("a"), track("b")], index: 0 }));
        state.update((s) => ({ ...s, playing: true }));
        state.update((s) => ({ ...s, index: 1 }));
        state.update((s) => ({ ...s, playing: false }));
        stop();

        expect(seen).toEqual([
            { id: null, path: null, playing: false },
            { id: "a", path: "/music/a.flac", playing: false },
            { id: "a", path: "/music/a.flac", playing: true },
            { id: "b", path: "/music/b.flac", playing: true },
            { id: "b", path: "/music/b.flac", playing: false },
        ]);
    });

    it("ne prévient pas pour le reste de l'état ni pour la position", () => {
        state.update((s) => ({ ...s, queue: [track("a")], index: 0, playing: true }));
        const { seen, stop } = watch();

        state.update((s) => ({ ...s, volume: 0.3 }));
        state.update((s) => ({ ...s, shuffle: true, repeat: "all", buffering: true }));
        // morceaux ajoutés à la file sans changer celui en cours
        state.update((s) => ({ ...s, queue: [...s.queue, track("b"), track("c")] }));
        // même morceau, nouvel objet (file rechargée)
        state.update((s) => ({ ...s, queue: [track("a"), track("b")] }));
        time.set({ position: 12, duration: 240 });
        time.set({ position: 13, duration: 240 });
        stop();

        expect(seen).toHaveLength(1);
        expect(seen[0]).toEqual({ id: "a", path: "/music/a.flac", playing: true });
    });

    it("même id, chemin différent : prévient (le fichier a changé)", () => {
        state.update((s) => ({ ...s, queue: [track("a")], index: 0 }));
        const { seen, stop } = watch();

        state.update((s) => ({ ...s, queue: [track("a", "/music/autre.flac")] }));
        stop();

        expect(seen.map((v) => v.path)).toEqual(["/music/a.flac", "/music/autre.flac"]);
    });

    it("aucun morceau de la file pendant une radio, un épisode ou un fichier", () => {
        state.update((s) => ({ ...s, queue: [track("a")], index: 0, playing: true }));
        const { seen, stop } = watch();

        state.update((s) => ({ ...s, media: radio }));
        state.update((s) => ({ ...s, media: null }));
        stop();

        expect(seen).toEqual([
            { id: "a", path: "/music/a.flac", playing: true },
            { id: null, path: null, playing: true },
            { id: "a", path: "/music/a.flac", playing: true },
        ]);
    });

    it("index hors de la file : aucun morceau", () => {
        state.update((s) => ({ ...s, queue: [track("a")], index: 5 }));
        expect(get(currentTrack)).toEqual({ id: null, path: null, playing: false });
    });
});
