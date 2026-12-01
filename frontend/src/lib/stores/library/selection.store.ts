import { writable, derived, get } from "svelte/store";
import type { TrackListRow } from "$lib/types/response/library";

/**
 * La sélection multiple des vues de bibliothèque (reprise de la 0.4, selection.store).
 *
 * Tout est ramené à des pistes, tout de suite : cocher un album, un artiste, un
 * genre ou un dossier y verse ses morceaux. Le compteur annonce alors « 47
 * titres » et chaque action (file, playlist, tags) ne connaît qu'une sorte
 * d'objet. `groupes` retient ce qu'un groupe a apporté, pour savoir le décocher.
 */

type SelectionState = {
    active: boolean;
    /** Pistes sélectionnées, par identifiant. */
    tracks: Map<string, TrackListRow>;
    /** Groupes cochés → identifiants des pistes qu'ils ont apportées. */
    groupes: Map<string, string[]>;
    /** Dernier élément cliqué, point de départ d'une plage. */
    ancre: string | null;
};

const state = writable<SelectionState>({ active: false, tracks: new Map(), groupes: new Map(), ancre: null });

// Ordre de la liste affichée, déclaré par la vue. Hors de l'état : le redéclarer à chaque
// lot chargé ne doit pas réveiller toutes les lignes abonnées.
let ordre: string[] = [];
let catalogue: Map<string, TrackListRow> = new Map();
/** La vue courante a déclaré des pistes : « Tout sélectionner » a un sens. */
const declared = writable(false);
/** Toutes les pistes de la vue quand elle n'en charge qu'une partie (onglet Morceaux). */
let loadAll: (() => Promise<{ id: string; track: TrackListRow }[]>) | null = null;

export const selectionStore = {
    subscribe: derived(state, ($s) => ({
        active: $s.active,
        tracks: $s.tracks,
        count: $s.tracks.size,
        ids: new Set($s.tracks.keys()),
        groupes: new Set($s.groupes.keys()),
        ancre: $s.ancre,
    })).subscribe,

    start() {
        state.update((s) => ({ ...s, active: true, tracks: new Map(), groupes: new Map(), ancre: null }));
    },

    stop() {
        state.set({ active: false, tracks: new Map(), groupes: new Map(), ancre: null });
    },

    /** Déclare l'ordre de la liste affichée (sélection par plage) ; rend de quoi l'effacer. */
    setOrder(items: { id: string; track: TrackListRow }[]): () => void {
        const mine = items.map((i) => i.id);
        catalogue = new Map(items.map((i) => [i.id, i.track]));
        ordre = mine;
        declared.set(mine.length > 0);
        return () => {
            if (ordre !== mine) return;
            ordre = [];
            catalogue = new Map();
            declared.set(false);
        };
    },

    canSelectAll: { subscribe: declared.subscribe },

    /** Fournit toutes les pistes d'une vue chargée par lots ; rend de quoi le retirer. */
    provideAll(fn: () => Promise<{ id: string; track: TrackListRow }[]>): () => void {
        loadAll = fn;
        return () => {
            if (loadAll === fn) loadAll = null;
        };
    },

    async selectEverything() {
        if (loadAll) selectionStore.selectAll(await loadAll());
        else selectionStore.selectAllVisible();
    },

    toggle(id: string, track: TrackListRow) {
        state.update((s) => {
            const next = new Map(s.tracks);
            if (next.has(id)) next.delete(id);
            else next.set(id, track);
            return { ...s, tracks: next, ancre: id };
        });
    },

    /** Étend la sélection de l'ancre jusqu'à `id` ; sans ancre, un clic simple. */
    selectRange(id: string) {
        const s = get(state);
        if (!s.ancre || ordre.length === 0) {
            const track = catalogue.get(id);
            if (track) selectionStore.toggle(id, track);
            return;
        }
        const depart = ordre.indexOf(s.ancre);
        const arrivee = ordre.indexOf(id);
        if (depart < 0 || arrivee < 0) return;
        const [bas, haut] = depart <= arrivee ? [depart, arrivee] : [arrivee, depart];
        state.update((st) => {
            const next = new Map(st.tracks);
            for (const cle of ordre.slice(bas, haut + 1)) {
                const track = catalogue.get(cle);
                if (track) next.set(cle, track);
            }
            // L'ancre ne bouge pas, comme dans un explorateur de fichiers.
            return { ...st, tracks: next };
        });
    },

    /** Coche ou décoche un groupe avec toutes ses pistes. */
    toggleGroup(cle: string, items: { id: string; track: TrackListRow }[]) {
        state.update((s) => {
            const groupes = new Map(s.groupes);
            const tracks = new Map(s.tracks);
            const apportees = groupes.get(cle);
            if (apportees) {
                // Une piste cochée à la main avant le groupe survit à son décochage.
                for (const id of apportees) tracks.delete(id);
                groupes.delete(cle);
            } else {
                const ajoutees: string[] = [];
                for (const item of items) {
                    if (!tracks.has(item.id)) ajoutees.push(item.id);
                    tracks.set(item.id, item.track);
                }
                groupes.set(cle, ajoutees);
            }
            return { ...s, tracks, groupes };
        });
    },

    has(id: string): boolean {
        return get(state).tracks.has(id);
    },

    hasGroup(cle: string): boolean {
        return get(state).groupes.has(cle);
    },

    selectAllVisible() {
        state.update((s) => {
            const next = new Map(s.tracks);
            for (const id of ordre) {
                const track = catalogue.get(id);
                if (track) next.set(id, track);
            }
            return { ...s, tracks: next };
        });
    },

    selectAll(items: { id: string; track: TrackListRow }[]) {
        state.update((s) => {
            const next = new Map(s.tracks);
            for (const item of items) next.set(item.id, item.track);
            return { ...s, tracks: next };
        });
    },

    deselectAll() {
        state.update((s) => ({ ...s, tracks: new Map(), groupes: new Map(), ancre: null }));
    },

    getSelectedTracks(): TrackListRow[] {
        return Array.from(get(state).tracks.values());
    },

    /** Un clic droit sur une ligne déjà cochée agit sur toute la sélection ; ailleurs, sur la ligne. */
    targetsFor(id: string, track: TrackListRow): TrackListRow[] {
        const s = get(state);
        if (s.active && s.tracks.has(id)) return Array.from(s.tracks.values());
        return [track];
    },
};
