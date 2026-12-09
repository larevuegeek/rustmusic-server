// Quand une écoute compte : pour le compteur d'écoutes (réglage « Compter un morceau comme
// écouté », Lecture), et pour ListenBrainz / Last.fm, qui gardent leur propre règle.

/** Position (s) à laquelle le morceau compte comme écouté ; `null` sans durée connue
 *  (il compte alors à la fin). `auto` : après 1 min, ou à la moitié d'un morceau plus court. */
export function playCountAt(duration: number, setting: string | null | undefined): number | null {
    if (!(duration > 0)) return null;
    const pct = Number(setting);
    return Number.isFinite(pct) && pct > 0 ? (duration * pct) / 100 : Math.min(60, duration / 2);
}

/** Règle commune de ListenBrainz et Last.fm : morceau de 30 s au moins, écouté à moitié
 *  ou pendant 4 min. `null` quand il ne compte pas. */
export function scrobbleAt(duration: number): number | null {
    return duration >= 30 ? Math.min(duration / 2, 240) : null;
}
