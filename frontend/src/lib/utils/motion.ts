// Mouvement réduit (réglage du système) : les transitions Svelte de
// l'habillage passent à zéro, comme ses animations CSS (shell.css).

const media = typeof window !== "undefined" ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;

/** La durée voulue, ou 0 si le système demande moins de mouvement. */
export function motion(ms: number): number {
    return media?.matches ? 0 : ms;
}
