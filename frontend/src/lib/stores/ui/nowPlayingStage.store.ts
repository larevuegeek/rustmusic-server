import { derived, get, readable } from "svelte/store";

import { settingsStore } from "$lib/stores/settings/settings.store";

// Panneau « En cours » à gauche des panneaux File et Paroles (#81). Deux modes, choisis
// dans l'en-tête de ces panneaux et retenus par profil : le lecteur à gauche, ou le fond
// flouté seul (comme avant). Sur un écran étroit, il n'y a pas la place : fond flouté.

/** Écran assez large pour les deux panneaux côte à côte. */
const large = readable(false, (set) => {
    if (typeof window === "undefined") return;
    const mq = window.matchMedia("(min-width: 1024px)");
    set(mq.matches);
    const suivre = () => set(mq.matches);
    mq.addEventListener("change", suivre);
    return () => mq.removeEventListener("change", suivre);
});

/** Le mode choisi (vrai = lecteur à gauche). */
export const stageEnabled = derived(settingsStore, ($s) => $s.now_playing_stage !== "false");

/** Le panneau est affiché : mode choisi et écran large. */
export const stageShown = derived([stageEnabled, large], ([$on, $large]) => $on && $large);

/** Derrière le lecteur et la file : la pochette floutée (#93), sinon la page en transparence (#94). */
export const stageOnCover = derived(settingsStore, ($s) => $s.now_playing_backdrop === "cover");

/** Le lecteur et la file apparaissent en fondu au lieu de glisser (#94). */
export const stageFade = derived(settingsStore, ($s) => $s.now_playing_motion === "fade");

/** L'en-tête des panneaux ne propose le choix que là où il change quelque chose. */
export const stageAvailable = large;

export function setStage(on: boolean) {
    if (get(stageEnabled) !== on) settingsStore.set("now_playing_stage", on ? "true" : "false");
}
