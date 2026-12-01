// Mode « mini-lecteur » (et son micro-lecteur, la pochette seule).
//
// La 0.4 réduisait sa fenêtre en un lecteur compact toujours au premier plan.
// Dans le navigateur, l'équivalent est une fenêtre d'incrustation (Document
// Picture-in-Picture, Chrome et Edge) : toujours au-dessus, et dans la même
// page, donc avec le même lecteur — la musique ne s'interrompt pas. Ailleurs,
// le mini-lecteur prend la place de l'application dans l'onglet.

import { mount, unmount } from "svelte";
import { get, writable } from "svelte/store";

export const miniPlayerActive = writable(false);
/** Micro-lecteur : sous-mode du mini, la pochette seule dans un carré. */
export const microPlayerActive = writable(false);
/** Le mini-lecteur vit dans sa propre fenêtre (incrustation) plutôt que dans l'onglet. */
export const miniInWindow = writable(false);

type PipApi = { requestWindow(options: { width: number; height: number }): Promise<Window>; window: Window | null };

const pipApi = (): PipApi | null =>
    typeof window === "undefined" ? null : ((window as unknown as { documentPictureInPicture?: PipApi }).documentPictureInPicture ?? null);

/** Largeur du mini, hauteur repliée et dépliée (file ou paroles), côté du micro. */
const MINI_W = 380;
const MINI_H = 252;
const PANEL_H = 300;
const MICRO = 240;

let pip: Window | null = null;
let mounted: ReturnType<typeof mount> | null = null;
let themeWatch: MutationObserver | null = null;
let collapsedH = MINI_H;
let expanded = false;

/** Les feuilles de style de l'application, recopiées dans la fenêtre d'incrustation. */
function copyStyles(target: Document) {
    for (const sheet of [...document.styleSheets]) {
        try {
            const style = target.createElement("style");
            style.textContent = [...sheet.cssRules].map((r) => r.cssText).join("\n");
            target.head.appendChild(style);
        } catch {
            // Feuille d'une autre origine : liée plutôt que recopiée
            if (!sheet.href) continue;
            const link = target.createElement("link");
            link.rel = "stylesheet";
            link.href = sheet.href;
            target.head.appendChild(link);
        }
    }
}

/** Thème, contraste et langue suivent l'application, même changés pendant que la fenêtre est ouverte. */
function followTheme(target: Document) {
    const sync = () => {
        target.documentElement.className = document.documentElement.className;
        target.documentElement.lang = document.documentElement.lang;
    };
    sync();
    themeWatch = new MutationObserver(sync);
    themeWatch.observe(document.documentElement, { attributes: true, attributeFilter: ["class", "lang"] });
}

function resize(width: number, height: number) {
    try {
        pip?.resizeTo(Math.round(width + (pip.outerWidth - pip.innerWidth)), Math.round(height + (pip.outerHeight - pip.innerHeight)));
    } catch {
        // Redimensionnement refusé (pas de geste de l'utilisateur) : la fenêtre garde sa taille
    }
}

async function openWindow(api: PipApi): Promise<boolean> {
    try {
        pip = await api.requestWindow({ width: MINI_W, height: MINI_H });
    } catch {
        return false;
    }
    const doc = pip.document;
    doc.title = document.title;
    copyStyles(doc);
    followTheme(doc);
    doc.body.style.margin = "0";
    doc.body.style.overflow = "hidden";

    const { default: MiniPlayer } = await import("$lib/components/player/MiniPlayer.svelte");
    mounted = mount(MiniPlayer, { target: doc.body, props: { fenetre: true } });

    // Fermée par l'utilisateur (croix du système) ou par le bouton « Revenir » : on range tout
    pip.addEventListener("pagehide", () => {
        if (mounted) unmount(mounted);
        mounted = null;
        themeWatch?.disconnect();
        themeWatch = null;
        pip = null;
        expanded = false;
        miniInWindow.set(false);
        miniPlayerActive.set(false);
        microPlayerActive.set(false);
    });
    miniInWindow.set(true);
    return true;
}

export async function enterMiniPlayer() {
    if (get(miniPlayerActive)) return;
    miniPlayerActive.set(true);
    const api = pipApi();
    // Sans incrustation possible : le mini-lecteur dans l'onglet
    if (!api || !(await openWindow(api))) miniInWindow.set(false);
}

export function exitMiniPlayer() {
    microPlayerActive.set(false);
    if (pip) {
        pip.close();
        window.focus();
        return;
    }
    miniPlayerActive.set(false);
}

export function toggleMiniPlayer() {
    if (get(miniPlayerActive)) exitMiniPlayer();
    else void enterMiniPlayer();
}

/** File ou paroles dépliées : la fenêtre s'agrandit vers le bas. */
export function setMiniExpanded(open: boolean) {
    expanded = open;
    if (!get(microPlayerActive)) resize(MINI_W, collapsedH + (open ? PANEL_H : 0));
}

/** Hauteur réelle de la partie repliée, mesurée par le composant : la fenêtre s'y ajuste au pixel. */
export function reportCollapsedHeight(height: number) {
    if (height <= 0 || Math.abs(height - collapsedH) < 1) return;
    collapsedH = height;
    if (!expanded && !get(microPlayerActive)) resize(MINI_W, collapsedH);
}

export function enterMicroPlayer() {
    microPlayerActive.set(true);
    resize(MICRO, MICRO);
}

export function exitMicroPlayer() {
    microPlayerActive.set(false);
    resize(MINI_W, collapsedH + (expanded ? PANEL_H : 0));
}
