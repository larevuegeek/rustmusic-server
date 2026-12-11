// La grille de l'accueil : colonnes, tailles des blocs, placement ligne par ligne, règles
// de dépôt et hauteur aimantée. Mêmes règles que RustMusic 0.5.3 (mapper/home/home_layout.rs).
import { HOME_WIDGETS, type HomeWidget } from "./homeWidgets";

/** Largeur d'un bloc : S 1 colonne, M 2, L 3, XL toute la ligne. */
export type Size = "S" | "M" | "L" | "XL";
export const SIZES: readonly Size[] = ["S", "M", "L", "XL"];

export type Sizes = Record<HomeWidget, Size>;
/** Hauteurs choisies à la main, en px ; absente = automatique. */
export type Heights = Partial<Record<HomeWidget, number>>;

export const MIN_HEIGHT = 140;
export const MAX_HEIGHT = 2000;
const HEIGHT_STEP = 20;
const SNAP = 28;

const KEYS: readonly HomeWidget[] = HOME_WIDGETS.map((w) => w.cle);
const isKey = (k: string): k is HomeWidget => (KEYS as readonly string[]).includes(k);

/** Colonnes occupées, jamais plus que `cols`. */
export function span(size: Size, cols: number): number {
    const n = size === "S" ? 1 : size === "M" ? 2 : size === "L" ? 3 : cols;
    return Math.max(1, Math.min(n, cols));
}

/** La taille qui occupe `n` colonnes : la ligne entière devient XL. */
export function fromSpan(n: number, cols: number): Size {
    if (n >= cols) return "XL";
    if (n <= 1) return "S";
    return n === 2 ? "M" : "L";
}

/** Taille d'un bloc dans la disposition par défaut, « En bandes » : toute la ligne (#87). */
export function defaultSize(_key: HomeWidget): Size {
    return "XL";
}

function objet(saved: string | null | undefined): Record<string, unknown> {
    try {
        const v = JSON.parse(saved ?? "{}");
        return v && typeof v === "object" && !Array.isArray(v) ? v : {};
    } catch {
        return {};
    }
}

/** `home_sizes` lu avec tolérance : JSON illisible, bloc ou taille inconnus → défaut. */
export function parseSizes(saved: string | null | undefined): Sizes {
    const lu = objet(saved);
    return Object.fromEntries(
        KEYS.map((k) => [k, SIZES.includes(lu[k] as Size) ? (lu[k] as Size) : defaultSize(k)]),
    ) as Sizes;
}

/** `home_heights` lu avec tolérance : bornées à [140, 2000], clés inconnues ignorées. */
export function parseHeights(saved: string | null | undefined): Heights {
    const out: Heights = {};
    for (const [k, h] of Object.entries(objet(saved))) {
        if (isKey(k) && typeof h === "number" && Number.isFinite(h)) out[k] = Math.round(clamp(h, MIN_HEIGHT, MAX_HEIGHT));
    }
    return out;
}

const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));

/** Colonnes d'après la largeur de la zone de contenu (px). */
export function columns(width: number): number {
    if (width < 640) return 1;
    if (width < 1100) return 2;
    if (width < 1700) return 3;
    return 4;
}

/** Écart entre blocs : 18 px (1 col), 22 px (2), 28 px (3–4). */
export function gap(cols: number): number {
    return cols <= 1 ? 18 : cols === 2 ? 22 : 28;
}

export type Cell = { key: HomeWidget; span: number };
export type Slot = ({ kind: "block" } & Cell) | { kind: "free"; span: number; after: HomeWidget };

/** Les lignes : un bloc passe à la ligne quand il ne tient plus dans la ligne en cours. */
export function rows(keys: readonly HomeWidget[], sizes: Sizes, cols: number): Cell[][] {
    const out: Cell[][] = [];
    let used = 0;
    for (const key of keys) {
        const n = span(sizes[key] ?? defaultSize(key), cols);
        if (used + n > cols || out.length === 0) {
            out.push([]);
            used = 0;
        }
        out[out.length - 1].push({ key, span: n });
        used += n;
    }
    return out;
}

/** Range les blocs ligne par ligne. `fill` (affichage) : le dernier bloc d'une ligne
 *  incomplète la comble ; sinon la place restante devient une place libre. */
export function place(keys: readonly HomeWidget[], sizes: Sizes, cols: number, fill: boolean): Slot[] {
    const slots: Slot[] = [];
    for (const row of rows(keys, sizes, cols)) {
        const rest = Math.max(0, cols - row.reduce((s, c) => s + c.span, 0));
        if (rest > 0 && fill) row[row.length - 1].span += rest;
        const after = row[row.length - 1].key;
        slots.push(...row.map((c): Slot => ({ kind: "block", ...c })));
        if (rest > 0 && !fill) slots.push({ kind: "free", span: rest, after });
    }
    return slots;
}

/** Où un bloc est lâché. */
export type DropAt =
    | { kind: "free"; after: HomeWidget }
    | { kind: "beside"; target: HomeWidget; before: boolean }
    | { kind: "between"; target: HomeWidget; before: boolean };

/** Le nouvel ordre et les nouvelles tailles après un dépôt, calculés depuis les tailles du début du glisser. */
export function drop(
    order: readonly HomeWidget[],
    startSizes: Sizes,
    hidden: readonly string[],
    dragged: HomeWidget,
    at: DropAt,
    cols: number,
): { order: HomeWidget[]; sizes: Sizes } {
    const sizes = { ...startSizes };
    const next = order.filter((k) => k !== dragged);
    const visible = next.filter((k) => !hidden.includes(k));
    const lignes = rows(visible, sizes, cols);
    const rowOf = (key: HomeWidget) => lignes.find((r) => r.some((c) => c.key === key));
    const width = (row: Cell[]) => row.reduce((s, c) => s + c.span, 0);
    const n = span(sizes[dragged] ?? defaultSize(dragged), cols);
    let target: HomeWidget;
    let after: boolean;
    if (at.kind === "free") {
        const row = rowOf(at.after);
        const placeLibre = Math.max(1, row ? cols - width(row) : cols);
        sizes[dragged] = fromSpan(placeLibre, cols);
        [target, after] = [at.after, true];
    } else if (at.kind === "beside") {
        const row = rowOf(at.target);
        if (row) {
            const placeLibre = Math.max(0, cols - width(row));
            if (placeLibre >= 1) {
                sizes[dragged] = fromSpan(Math.min(n, placeLibre), cols);
            } else {
                // Ligne pleine : le plus large cède une colonne au bloc glissé.
                let widest: Cell | null = null;
                for (const c of row) if (c.span > 1 && (!widest || c.span > widest.span)) widest = c;
                if (widest) {
                    sizes[widest.key] = fromSpan(widest.span - 1, cols);
                    sizes[dragged] = "S";
                }
            }
        }
        [target, after] = [at.target, !at.before];
    } else {
        sizes[dragged] = "XL";
        [target, after] = [at.target, !at.before];
    }
    const i = next.indexOf(target);
    next.splice(i < 0 ? next.length : after ? i + 1 : i, 0, dragged);
    return { order: next, sizes };
}

/** Hauteur tirée : 140 minimum, pas de 20 px, aimantée (±28 px) à la hauteur d'un voisin. */
export function resizedHeight(start: number, dy: number, neighbours: readonly number[]): number {
    const raw = start + dy;
    let snap: number | null = null;
    for (const n of neighbours) {
        if (Math.abs(raw - n) <= SNAP && (snap === null || Math.abs(raw - n) < Math.abs(raw - snap))) snap = n;
    }
    return clamp(snap ?? Math.round(raw / HEIGHT_STEP) * HEIGHT_STEP, MIN_HEIGHT, MAX_HEIGHT);
}

/** Une disposition toute faite : ordre, tailles, blocs masqués. */
export type Preset = { key: string; label: string; order: HomeWidget[]; sizes: Size[]; hidden: HomeWidget[] };

export const PRESETS: readonly Preset[] = [
    {
        key: "rows",
        label: "home.layout_rows",
        order: ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"],
        sizes: ["XL", "XL", "XL", "XL", "XL", "XL", "XL", "XL"],
        hidden: [],
    },
    {
        key: "balanced",
        label: "home.layout_balanced",
        order: ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"],
        sizes: ["XL", "XL", "M", "M", "L", "S", "XL", "XL"],
        hidden: [],
    },
    {
        key: "dashboard",
        label: "home.layout_dashboard",
        order: ["resume", "genres", "for_you", "custom_mixes", "decades", "playlists", "recently_added", "recently_played"],
        sizes: ["L", "S", "XL", "M", "M", "M", "M", "XL"],
        hidden: [],
    },
    {
        key: "clean",
        label: "home.layout_clean",
        order: ["resume", "for_you", "recently_added", "playlists", "custom_mixes", "decades", "genres", "recently_played"],
        sizes: ["XL", "XL", "XL", "XL", "XL", "XL", "XL", "XL"],
        hidden: ["custom_mixes", "decades", "genres", "recently_played"],
    },
];

export function presetSizes(p: Preset): Sizes {
    return Object.fromEntries(p.order.map((k, i) => [k, p.sizes[i]])) as Sizes;
}

/** L'état courant est cette disposition (ordre, tailles et blocs masqués). */
export function presetMatches(p: Preset, order: readonly HomeWidget[], sizes: Sizes, hidden: readonly string[]): boolean {
    return (
        order.length === p.order.length &&
        order.every((k, i) => k === p.order[i]) &&
        p.order.every((k, i) => sizes[k] === p.sizes[i]) &&
        hidden.length === p.hidden.length &&
        p.hidden.every((h) => hidden.includes(h))
    );
}

/** Aperçu d'une disposition : colonnes de chaque bloc, ligne par ligne, à 4 colonnes. */
export function presetPreview(p: Preset): number[][] {
    const keys = p.order.filter((k) => !p.hidden.includes(k));
    return rows(keys, presetSizes(p), 4).map((r) => r.map((c) => c.span));
}

/** Présentation d'un bloc d'après sa largeur : 0 étroite (< 448 px), 1 moyenne (< 896), 2 large, 3 très large (≥ 1 280). */
export function tier(width: number): number {
    if (width < 448) return 0;
    if (width < 896) return 1;
    return width < 1280 ? 2 : 3;
}

/** Éléments d'au moins `min` px, séparés de `gapPx`, qui tiennent sur une ligne. */
export function fit(width: number, min: number, gapPx: number): number {
    return Math.max(1, Math.floor((width + gapPx) / (min + gapPx)));
}
