// Mode économe : ni flou, ni animation, ni décor. Posé en classe `eco` sur <html> (layout.css),
// que `motion()` lit aussi. Les autres réglages ne bougent pas : ils reviennent quand il s'éteint.

const LOCAL_KEY = "rustmusic.eco";

type Saved = { eco_mode: string; visual_effects: string };

/** Voulu par le profil ; les effets « Allégés » d'avant valent le mode économe. */
export const isEco = (s: Saved) => s.eco_mode === "true" || s.visual_effects === "light";

/** Les réglages à écrire pour l'allumer ou l'éteindre : l'ancien réglage ne le rallume pas. */
export const ecoSettings = (on: boolean): Saved => ({ eco_mode: on ? "true" : "false", visual_effects: "auto" });

/** Posé dans la page, et retenu par le navigateur pour le prochain chargement (app.html). */
export function applyEco(on: boolean) {
    document.documentElement.classList.toggle("eco", on);
    try {
        localStorage.setItem(LOCAL_KEY, on ? "on" : "off");
    } catch {
        // Seulement le premier affichage, animé le temps de lire les réglages.
    }
}

export const ecoApplied = () => typeof document !== "undefined" && document.documentElement.classList.contains("eco");
