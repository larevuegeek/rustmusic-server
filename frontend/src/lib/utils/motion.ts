// Mouvement réduit (réglage du système) ou mode économe : les transitions Svelte de
// l'habillage passent à zéro, comme ses animations CSS (shell.css, layout.css).
import { ecoApplied } from "#lib/utils/ecoMode.ts";

const media = typeof window !== "undefined" ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;

/** La durée voulue, ou 0 si le système ou le profil demande moins de mouvement. */
export function motion(ms: number): number {
    return media?.matches || ecoApplied() ? 0 : ms;
}
