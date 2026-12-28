/** Bande (px) le long d'un bord où la liste défile, et vitesse au contact du bord (px par image). */
const BAND = 48;
const MAX = 16;

/** Défilement d'une image pour un pointeur à `y` dans une zone : négatif vers le haut, 0 hors des bandes. */
export function edgeSpeed(y: number, top: number, bottom: number): number {
    const band = Math.min(BAND, (bottom - top) / 4);
    const near = (distance: number) => Math.ceil(MAX * Math.min(1, 1 - distance / band));
    if (y < top + band) return -near(y - top);
    if (y > bottom - band) return near(bottom - y);
    return 0;
}
