import { writable } from "svelte/store";

import { WHATS_NEW_VERSION, slidesFor } from "$lib/config/whatsNew";
import { readLocal, writeLocal } from "$lib/utils/storage";

// Nouveautés de la version (repris de la 0.4), retenues par navigateur.
// Valeur = version concernée : une version qui apporte ses diapos remet tout à zéro.
const VIEWED_KEY = "rm-whatsnew-viewed";
const HIDDEN_KEY = "rm-whatsnew-hidden";
const version = WHATS_NEW_VERSION;

type WhatsNewState = {
    /** Diapos de cette version déjà ouvertes : plus de pastille sur le mégaphone. */
    viewed: boolean;
    /** « Ne plus afficher » coché : plus d'ouverture à l'arrivée pour cette version. */
    hidden: boolean;
    open: boolean;
};

const browser = typeof window !== "undefined";

const state = writable<WhatsNewState>({
    viewed: browser && readLocal(VIEWED_KEY, null) === version,
    hidden: browser && readLocal(HIDDEN_KEY, null) === version,
    open: false,
});

export const whatsNew = {
    subscribe: state.subscribe,
    version,
    hasSlides: slidesFor(version).length > 0,
    markViewed() {
        writeLocal(VIEWED_KEY, version);
        state.update((s) => ({ ...s, viewed: true }));
    },
    setHidden(hidden: boolean) {
        writeLocal(HIDDEN_KEY, hidden ? version : "");
        state.update((s) => ({ ...s, hidden }));
    },
    setOpen: (open: boolean) => state.update((s) => ({ ...s, open })),
};
