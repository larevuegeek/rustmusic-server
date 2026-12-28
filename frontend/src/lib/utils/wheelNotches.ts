type Wheel = Pick<WheelEvent, "deltaX" | "deltaY" | "deltaMode" | "shiftKey">;

/** Distance (px) d'un cran : une souris en envoie davantage d'un coup, un pavé tactile s'en approche par petits pas. */
const NOTCH = 30;
/** Pixels par ligne ou par page, pour les navigateurs qui comptent ainsi (Firefox). */
const UNIT = [1, 33, 300];

/** Compte les crans de la molette ; les petits pas d'un pavé tactile s'additionnent. */
export class WheelNotches {
    private rest = 0;

    /** De combien changer le volume (%) : 5 par cran vers le haut, 1 avec Maj ; 0 tant qu'un cran n'est pas atteint. */
    volume(e: Wheel): number {
        // Avec Maj, le navigateur rend la molette horizontale.
        const delta = (e.deltaY || e.deltaX) * (UNIT[e.deltaMode] ?? 1);
        if (Math.sign(delta) !== Math.sign(this.rest)) this.rest = 0;
        this.rest += delta;
        if (Math.abs(this.rest) < NOTCH) return 0;
        const up = this.rest < 0;
        this.rest = 0;
        return (up ? 1 : -1) * (e.shiftKey ? 1 : 5);
    }
}
