/**
 * Grilles à remplissage : autant de colonnes que la largeur en loge, chacune d'au moins
 * `min` px (écart `gap` entre elles), et jamais moins de `floor`. Sur un grand écran, une
 * grille montre ainsi plus d'éléments au lieu de les grossir ; l'appelant charge autant
 * d'éléments que de colonnes pour remplir des lignes entières.
 */
export function fitColumns(width: number, min: number, gap: number, floor = 1): number {
    if (width <= 0) return floor;
    return Math.max(floor, Math.floor((width + gap) / (min + gap)));
}

/** `grid-template-columns` de `columns` colonnes égales. */
export function gridColumns(columns: number): string {
    return `repeat(${columns}, minmax(0, 1fr))`;
}
