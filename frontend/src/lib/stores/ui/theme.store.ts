// Thème de l'interface : celui du système, clair, sombre, ou contraste élevé ;
// couleur d'accent. Appliqué par des classes sur <html> (`dark`, `contrast`) et
// les variables `--acc-*`, dès le chargement par le script de app.html.
//
// Comme la 0.4, le choix est gardé par profil (réglages `theme`, `contrast`,
// `accent_color`) ; ce navigateur en garde une copie pour peindre la page dans
// le bon thème avant d'avoir reçu les réglages.

import { get, writable } from "svelte/store";

import { settingsLoaded, settingsStore } from "$lib/stores/settings/settings.store";
import { accentVariables, DEFAULT_ACCENT } from "$lib/utils/accent";

export type Theme = "system" | "light" | "dark" | "contrast";

const KEY = "rustmusic.theme";
const CONTRAST_KEY = "rustmusic.contrast";
const ACCENT_KEY = "rustmusic.accent";
export const THEMES: Theme[] = ["system", "light", "dark", "contrast"];

function read(key: string): string | null {
    try {
        return localStorage.getItem(key);
    } catch {
        return null;
    }
}

function write(key: string, value: string | null) {
    try {
        if (value === null) localStorage.removeItem(key);
        else localStorage.setItem(key, value);
    } catch {
        // stockage indisponible : le choix ne survit pas
    }
}

function saved(): Theme {
    const value = read(KEY) as Theme | null;
    return value && THEMES.includes(value) ? value : "system";
}

const media = typeof window !== "undefined" ? window.matchMedia("(prefers-color-scheme: dark)") : null;

/** Contraste élevé posé à part (0.4 : réglage `contrast`), en plus du thème « contraste ». */
export const highContrast = writable(typeof window !== "undefined" && read(CONTRAST_KEY) === "high");

function apply(theme: Theme, contrast: boolean) {
    if (typeof document === "undefined") return;
    const root = document.documentElement;
    // Le contraste élevé suit le clair ou le sombre du système
    const dark = theme === "dark" || ((theme === "system" || theme === "contrast") && !!media?.matches);
    root.classList.toggle("dark", dark);
    root.classList.toggle("contrast", theme === "contrast" || contrast);
}

/** Couleur d'accent : la palette `--acc-*` calculée depuis la couleur choisie (0.4). */
export function applyAccent(hex: string) {
    if (typeof document === "undefined") return;
    const root = document.documentElement;
    const valide = /^#[0-9a-f]{6}$/i.test(hex) && hex.toLowerCase() !== DEFAULT_ACCENT;
    for (const name of [...root.style].filter((p) => p.startsWith("--acc-"))) root.style.removeProperty(name);
    if (valide) {
        for (const [name, value] of Object.entries(accentVariables(hex))) root.style.setProperty(name, value);
        root.dataset.accent = "";
    } else {
        delete root.dataset.accent;
    }
    write(ACCENT_KEY, valide ? hex : null);
}

const writer = writable<Theme>(saved());
writer.subscribe((t) => apply(t, get(highContrast)));
highContrast.subscribe((c) => apply(get(writer), c));
media?.addEventListener("change", () => apply(get(writer), get(highContrast)));
if (typeof window !== "undefined") applyAccent(read(ACCENT_KEY) ?? "");

// Thème du serveur ↔ thème de la 0.4 : « auto » = celui du système.
const toProfil = (t: Theme) => (t === "light" ? "light" : t === "dark" ? "dark" : "auto");
const fromProfil = (value: string, current: Theme): Theme | null =>
    value === "light" ? "light" : value === "dark" ? "dark" : value === "auto" ? (current === "contrast" ? "contrast" : "system") : null;

function setLocal(value: Theme) {
    write(KEY, value);
    writer.set(value);
}

function setContrastLocal(on: boolean) {
    write(CONTRAST_KEY, on ? "high" : null);
    highContrast.set(on);
}

// Réglages du profil reçus (ou changés ailleurs) : ils l'emportent sur la copie du navigateur.
settingsStore.subscribe((s) => {
    if (!get(settingsLoaded)) return;
    const theme = fromProfil(s.theme, get(writer));
    if (theme && theme !== get(writer)) setLocal(theme);
    if (s.contrast === "high" || s.contrast === "normal") {
        const on = s.contrast === "high";
        if (on !== get(highContrast)) setContrastLocal(on);
    }
    applyAccent(s.accent_color);
});
settingsLoaded.subscribe((loaded) => {
    if (loaded) applyAccent(settingsStore.get("accent_color"));
});

export const theme = {
    subscribe: writer.subscribe,
    set(value: Theme) {
        // Le thème « contraste » du serveur = auto + contraste élevé ; en sortir le coupe
        const contrast = value === "contrast" ? true : get(writer) === "contrast" ? false : null;
        setLocal(value);
        if (contrast !== null) setContrastLocal(contrast);
        void settingsStore.setMany({ theme: toProfil(value), ...(contrast !== null ? { contrast: contrast ? "high" : "normal" } : {}) });
    },
    /** Contraste élevé, quel que soit le thème. */
    setContrast(on: boolean) {
        setContrastLocal(on);
        if (!on && get(writer) === "contrast") setLocal("system");
        void settingsStore.set("contrast", on ? "high" : "normal");
    },
    /** Thème suivant (bouton de l'en-tête). */
    cycle() {
        const current = get(writer);
        theme.set(THEMES[(THEMES.indexOf(current) + 1) % THEMES.length]);
    },
};
