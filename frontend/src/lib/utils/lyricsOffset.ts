// Décalage des paroles (ms) : il compense le retard de l'appareil qui joue (enceinte
// Bluetooth, télé), pas un défaut du morceau. Positif : les paroles viennent plus tard.

export const OFFSET_MAX = 2000;
export const OFFSET_STEP = 50;
/** Écart toléré entre l'instant demandé et celui où la lecture reprend (s). */
const SEEK_SLACK = 0.1;

/** Au pas le plus proche, dans les bornes ; 0 pour une valeur illisible. */
export function roundedOffset(ms: number): number {
    if (!Number.isFinite(ms)) return 0;
    return Math.min(OFFSET_MAX, Math.max(-OFFSET_MAX, Math.round(ms / OFFSET_STEP) * OFFSET_STEP)) || 0;
}

/** Où aller (s) pour entendre la ligne `at` en entier : plus tôt si ses paroles sont avancées. */
export const seekTarget = (at: number, offset: number) => Math.max(0, at + Math.min(0, offset) / 1000);

/** Instant des paroles à montrer (s) ; `clicked` : la ligne cliquée reste allumée le temps que le son la rejoigne. */
export function shownPosition(position: number, offset: number, clicked: number | null): number {
    const shown = position - offset / 1000;
    return clicked !== null && position + SEEK_SLACK >= seekTarget(clicked, offset) ? Math.max(shown, clicked) : shown;
}
