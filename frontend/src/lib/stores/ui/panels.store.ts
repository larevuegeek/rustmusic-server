// Panneaux du lecteur, ouverts depuis le dock, les raccourcis ou le mini-lecteur :
// file d'attente et paroles (glissés depuis la droite, comme la 0.4), lecture
// sur le serveur (carte son ou appareil du réseau).

import { writable } from "svelte/store";

export const queuePanelOpened = writable(false);
export const lyricsPanelOpened = writable(false);

/** Un panneau à droite à la fois : ouvrir la file referme les paroles, et inversement. */
export function toggleQueuePanel() {
    lyricsPanelOpened.set(false);
    queuePanelOpened.update((open) => !open);
}
export const closeQueuePanel = () => queuePanelOpened.set(false);

export function toggleLyricsPanel() {
    queuePanelOpened.set(false);
    lyricsPanelOpened.update((open) => !open);
}
export const closeLyricsPanel = () => lyricsPanelOpened.set(false);

/** Les deux sont les onglets d'un même panneau (#71) : passer de l'un à l'autre sans le fermer. */
export type PanelTab = "queue" | "lyrics";
export function showPanel(tab: PanelTab) {
    queuePanelOpened.set(tab === "queue");
    lyricsPanelOpened.set(tab === "lyrics");
}
export function closePanels() {
    queuePanelOpened.set(false);
    lyricsPanelOpened.set(false);
}

/** Télécommande de la lecture sur le serveur : sa carte son, ou l'appareil réseau choisi. */
export type ServerTarget = "local" | "network";
export const serverPanel = writable<ServerTarget | null>(null);

/** Mode « Organiser » de la barre latérale, demandé depuis un menu. */
export const sidebarOrganize = writable(false);
