import { hue } from "$lib/utils/text";
import { isDated, decadeOf, shortDecade, decadeHue } from "$lib/utils/period";
import type { Barre } from "$lib/components/library/common/BarsCard.svelte";
import type { TrackListRow } from "$lib/types/response/library";

// Ce que contient une liste de titres, pour les cartes de données des fiches (mix, niveau
// de qualité) : ses genres principaux, ses décennies, ses formats.

type T = (key: string, params?: Record<string, string | number>) => string;

/** Les genres les plus présents (casse ignorée), liés à leur page. */
export function genreBars(tracks: TrackListRow[], libraryId: number, top = 5): Barre[] {
    const n = new Map<string, { label: string; n: number }>();
    for (const x of tracks) {
        const g = x.genre?.trim();
        if (!g) continue;
        const k = g.toLowerCase();
        const e = n.get(k) ?? { label: g, n: 0 };
        e.n++;
        n.set(k, e);
    }
    return [...n.entries()]
        .sort((a, b) => b[1].n - a[1].n || a[1].label.localeCompare(b[1].label))
        .slice(0, top)
        .map(([k, e]) => ({ cle: k, label: e.label, n: e.n, couleur: `oklch(0.7 0.17 ${hue(k)})`, href: `/library/${libraryId}/genres/${encodeURIComponent(e.label)}` }));
}

/** Les décennies dans l'ordre, liées à leur page, puis les titres sans date. */
export function eraBars(tracks: TrackListRow[], libraryId: number, t: T, undated: string): Barre[] {
    const n = new Map<number, number>();
    let sans = 0;
    for (const x of tracks) {
        const y = parseInt(x.year ?? "", 10);
        if (isDated(y)) n.set(decadeOf(y), (n.get(decadeOf(y)) ?? 0) + 1);
        else sans++;
    }
    const barres: Barre[] = [...n.entries()]
        .sort((a, b) => a[0] - b[0])
        .map(([d, k]) => ({ cle: String(d), label: t("home.decade_name", { d: shortDecade(d) }), n: k, couleur: `oklch(0.7 0.15 ${decadeHue(d)})`, href: `/library/${libraryId}/years/${d}` }));
    if (sans) barres.push({ cle: "sans", label: undated, n: sans, couleur: "var(--rg-mu2)", href: null });
    return barres;
}

/** Les formats de fichier (FLAC, ALAC, MP3…), les plus présents d'abord. */
export function formatBars(tracks: TrackListRow[], unknown: string): Barre[] {
    const n = new Map<string, number>();
    for (const x of tracks) {
        const f = (x.audio_format || x.extension || "").toUpperCase();
        n.set(f, (n.get(f) ?? 0) + 1);
    }
    return [...n.entries()]
        .sort((a, b) => b[1] - a[1])
        .map(([f, k]) => ({ cle: f || "?", label: f || unknown, n: k, couleur: `oklch(0.68 0.12 ${hue(f)})`, href: null }));
}

/** De quand à quand : « 1972 – 2019 », une seule année, ou rien. */
export function yearSpan(tracks: TrackListRow[]): string | null {
    const ans = tracks.map((x) => parseInt(x.year ?? "", 10)).filter((y) => isDated(y));
    if (!ans.length) return null;
    const [min, max] = [Math.min(...ans), Math.max(...ans)];
    return min === max ? String(min) : `${min} – ${max}`;
}
