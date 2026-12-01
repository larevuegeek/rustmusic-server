import { get, writable } from "svelte/store";
import { invalidateAll } from "$app/navigation";

import { t } from "$lib/i18n/i18n";
import { sendJson } from "$lib/api/json";
import { libraryStore } from "$lib/stores/library/library.store";
import { popinStore } from "$lib/stores/ui/popin/popin.store";
import ArtistCheckPopin from "$lib/components/library/common/popin/ArtistCheckPopin.svelte";
import type { LibraryTasks } from "$lib/types/response/library";

// Artistes multiples (repris de la 0.4, artistCheck.store) : état en direct de la
// vérification, que la fenêtre de bilan affiche. La 0.4 écoutait les événements de
// Tauri ; ici, le suivi des tâches du serveur (GET /api/libraries/tasks, interrogé
// chaque seconde pendant la vérification) donne le dernier événement : chaque nom
// tranché vu passer entre au fil, le bilan complet vient du serveur à la fin.

export type LiveItem = { name: string; decision: "split" | "whole" | "unknown"; parts: string[] };
type State = {
    running: boolean;
    done: number;
    total: number;
    current: string;
    /** Les noms déjà tranchés, dans l'ordre. */
    live: LiveItem[];
    /** Photos connues des artistes vus pendant la vérification (clé : nom en minuscules). */
    images: Record<string, string>;
    /** Début de la vérification (ms), pour estimer le temps restant. */
    startedAt: number;
    /** Le bilan à afficher une fois terminé. */
    runId: number | null;
    error: string | null;
};

export type RuleView = { name: string; parts: string[]; source: string };
export type CheckReport = {
    run: { id: number; started_at: string; finished_at: string | null; checked: number; error: string | null } | null;
    split: RuleView[];
    whole: RuleView[];
    unknown: RuleView[];
    run_unknown: number;
    images: Record<string, string>;
};

const freshState = (o: Partial<State> = {}): State => ({ running: true, done: 0, total: 0, current: "", live: [], images: {}, startedAt: Date.now(), runId: null, error: null, ...o });
const state = writable<State>(freshState({ running: false }));

/** La fin d'une vérification se reconnaît à un événement `artist-check-done` différent de celui d'avant. */
let doneAvant: string | null = null;
/** Lancée d'ici (fenêtre ouverte) ou découverte en cours (après un scan) : n'ouvrir le bilan qu'en cas de nouveauté. */
let silencieux = false;
let initialized = false;

const isPopinOpen = () => get(popinStore).component === ArtistCheckPopin;

/** La fenêtre : en direct pendant la vérification, puis le bilan. `one` : un seul nom à vérifier. */
export function openArtistReport(props: { one?: string } = {}) {
    popinStore.open(get(t)("artist_split.report_title"), ArtistCheckPopin, props, { size: "lg", flush: true, icon: "material-symbols:group-outline-rounded" });
}

async function finished(runId: number | null, error: string | null) {
    state.update((s) => ({ ...s, running: false, current: "", runId, error }));
    // Des artistes ont pu être séparés : listes et fiches changent.
    await invalidateAll();
    if (isPopinOpen() || !silencieux) return;
    if (get(state).live.some((x) => x.decision !== "whole")) openArtistReport();
}

function onTasks(tasks: LibraryTasks | null) {
    const p = tasks?.["artist-check-progress"];
    const d = tasks?.["artist-check-done"];
    const doneCle = d ? JSON.stringify(d) : null;
    const s = get(state);

    if (!s.running) {
        // Une vérification tourne sans nous (lancée après un scan, ou d'un autre appareil).
        if (p && p.done < p.total) {
            silencieux = true;
            doneAvant = doneCle;
            state.set(freshState());
        } else {
            doneAvant = doneCle;
            return;
        }
    }

    if (p && get(state).total !== 1) {
        state.update((st) => {
            const vu = p.decision && !st.live.some((x) => x.name === p.name);
            return {
                ...st,
                done: p.done,
                total: p.total,
                current: p.decision ? st.current : p.name,
                live: vu ? [...st.live, { name: p.name, decision: p.decision as LiveItem["decision"], parts: p.parts ?? [] }] : st.live,
                images: p.images && Object.keys(p.images).length ? { ...st.images, ...p.images } : st.images,
            };
        });
    }

    if (d && doneCle !== doneAvant && get(state).total !== 1) {
        doneAvant = doneCle;
        void finished(d.run_id, d.error);
    }
}

export const artistCheck = {
    subscribe: state.subscribe,

    /** Suit les tâches du serveur (une fois pour toute l'application). */
    init() {
        if (initialized) return;
        initialized = true;
        libraryStore.subscribe((s) => onTasks(s.tasks));
    },

    /** Toute la base (le serveur vérifie tous les noms douteux). La fenêtre s'ouvre tout de suite. */
    async start() {
        artistCheck.init();
        openArtistReport();
        if (get(state).running) return;
        silencieux = false;
        doneAvant = JSON.stringify(get(libraryStore).tasks?.["artist-check-done"] ?? null);
        if (doneAvant === "null") doneAvant = null;
        state.set(freshState());
        const { result, error } = await sendJson<boolean>("/api/libraries/artists/check-all", "POST");
        // Déjà en cours (`check`) : on suit celle-là.
        if (!result?.valid && !result?.errors?.check) {
            state.update((s) => ({ ...s, running: false, error: error ?? Object.values(result?.errors ?? {})[0] ?? "" }));
            return;
        }
        libraryStore.poke();
    },

    /** Un seul nom (menu « … » d'un artiste) : la fenêtre l'affiche en cours, puis son bilan. */
    async checkOne(name: string) {
        artistCheck.init();
        if (get(state).running) return openArtistReport();
        silencieux = false;
        state.set(freshState({ total: 1, current: name }));
        openArtistReport({ one: name });
        const { result, error } = await sendJson<number>("/api/libraries/artists/check", "POST", { name });
        if (result?.valid && result.data != null) await finished(result.data, null);
        else await finished(null, error ?? Object.values(result?.errors ?? {})[0] ?? "");
    },
};
