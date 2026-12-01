import { get } from "svelte/store";
// `t` désigne une piste partout ici : la traduction prend un autre nom.
import { t as tr, lang } from "$lib/i18n/i18n";
import { parseServerDate } from "$lib/utils/date";
import { formatSize } from "$lib/utils/format";
import { formatBitrate, formatChannels, formatCourt, formatRate, trackTier } from "$lib/utils/audioFormat";
import type { TrackListRow } from "$lib/types/response/library";

/**
 * Les colonnes du tableau des morceaux, définies une seule fois (repris de la 0.4,
 * config/trackColumns) : l'en-tête, la ligne et le sélecteur lisent la même
 * description, pour qu'une largeur ou un titre ne diverge jamais d'un côté.
 */

export type TrackColumn = {
    /** Identifiant stable, celui qu'on enregistre dans les préférences. */
    key: string;
    /** Intitulé de repli ; l'affichage passe par `columnLabel`, traduit au rendu. */
    label: string;
    /** Largeur de départ en pixels (un nombre : on la tire à la souris) ; la réglée la remplace. */
    width: number;
    /** Absorbe la place restante (le titre seul). */
    flexible?: boolean;
    /** Plancher de la colonne souple : au-delà, la zone défile plutôt que de rendre le titre illisible. */
    minWidth?: number;
    align?: "left" | "right";
    /** Chiffres à chasse fixe, pour que les colonnes de nombres s'alignent. */
    numeric?: boolean;
    /** Rendue par un composant plutôt que par du texte. */
    widget?: "rating" | "index" | "cover" | "title" | "quality";
    /** Texte de la cellule ; `null` laisse la cellule vide. */
    value?: (t: TrackListRow) => string | null;
    /** Clé de tri quand le texte affiché ne se range pas bien (durées, tailles). */
    sortOn?: (t: TrackListRow) => string | number | null;
    sortKind?: "text" | "number";
};

export type SortDir = "asc" | "desc";

/** Compare deux pistes selon une colonne ; les vides finissent toujours en bas. */
export function comparateur(col: TrackColumn, dir: SortDir): (a: TrackListRow, b: TrackListRow) => number {
    const lire = col.sortOn ?? ((t: TrackListRow) => col.value?.(t) ?? null);
    const signe = dir === "desc" ? -1 : 1;
    const numerique = col.sortKind === "number";

    return (a, b) => {
        const va = lire(a);
        const vb = lire(b);
        const videA = va === null || va === undefined || va === "";
        const videB = vb === null || vb === undefined || vb === "";
        if (videA && videB) return 0;
        if (videA) return 1;
        if (videB) return -1;
        if (numerique) return signe * (Number(va) - Number(vb));
        // `numeric` range « piste 2 » avant « piste 10 ».
        return signe * String(va).localeCompare(String(vb), undefined, { sensitivity: "base", numeric: true });
    };
}

/** Horodatage exploitable pour le tri, ou `null` si la date est illisible. */
function instant(iso: string | null | undefined): number | null {
    if (!iso) return null;
    return parseServerDate(iso)?.getTime() ?? null;
}

// ─── Lecture des tags du fichier ───
// `track.tags` porte le jeu complet des tags en JSON : l'analyser à chaque cellule
// serait absurde, d'où ce cache par piste, vidé quand la liste change.

type TagBag = { champs: Record<string, unknown>; libres: Record<string, string> };

const cacheTags = new Map<string, TagBag | null>();

/** À appeler quand la liste change : le cache ne doit pas survivre aux données. */
export function resetTagCache(): void {
    cacheTags.clear();
}

function readTags(track: TrackListRow): TagBag | null {
    const connu = cacheTags.get(track.id);
    if (connu !== undefined) return connu;

    let sac: TagBag | null = null;
    if (track.tags) {
        try {
            const brut = JSON.parse(track.tags);
            if (brut && typeof brut === "object") {
                const libres: Record<string, string> = {};
                // `custom_tags` : liste de paires (une clé peut revenir) ; on garde la première.
                if (Array.isArray(brut.custom_tags)) {
                    for (const paire of brut.custom_tags) {
                        if (Array.isArray(paire) && paire.length === 2) {
                            const [k, v] = paire;
                            if (typeof k === "string" && typeof v === "string" && !(k in libres)) libres[k] = v;
                        }
                    }
                }
                sac = { champs: brut, libres };
            }
        } catch {
            // Un tag illisible ne casse pas la liste : la cellule reste vide.
            sac = null;
        }
    }
    cacheTags.set(track.id, sac);
    return sac;
}

/** Valeur d'un tag : un champ nommé (`composer`) ou un tag libre préfixé (`custom:Label`). */
export function tagValue(track: TrackListRow, cle: string): string | null {
    const sac = readTags(track);
    if (!sac) return null;
    if (cle.startsWith("custom:")) return sac.libres[cle.slice("custom:".length)] ?? null;
    const v = sac.champs[cle];
    if (v === null || v === undefined) return null;
    if (typeof v === "string") return v.trim() || null;
    if (typeof v === "number" || typeof v === "boolean") return String(v);
    return null;
}

// ─── Mise en forme ───

function formatDuration(secondes: number | null): string | null {
    if (!secondes) return null;
    return `${Math.floor(secondes / 60)}:${String(Math.floor(secondes % 60)).padStart(2, "0")}`;
}

function date(iso: string | null | undefined): string | null {
    if (!iso) return null;
    return parseServerDate(iso)?.toLocaleDateString(get(lang)) ?? null;
}

// ─── Colonnes bâties sur les champs de la ligne ───

export const COLONNES_FIXES: TrackColumn[] = [
    // Numéro, pochette et titre font partie du registre : on peut s'en passer sur un écran étroit.
    { key: "index", label: "#", width: 20, align: "right", numeric: true, widget: "index", sortOn: (t) => t.track_number, sortKind: "number" },
    { key: "cover", label: "Pochette", width: 32, widget: "cover" },
    { key: "title", label: "Titre", width: 240, flexible: true, minWidth: 180, widget: "title", sortOn: (t) => t.title },
    { key: "artist", label: "Artiste", width: 160, value: (t) => t.artist },
    { key: "album", label: "Album", width: 176, value: (t) => t.album },
    { key: "album_artist", label: "Artiste d'album", width: 160, value: (t) => t.album_artist },
    { key: "year", label: "Année", width: 56, numeric: true, value: (t) => t.year },
    { key: "genre", label: "Genre", width: 112, value: (t) => t.genre },
    { key: "rating", label: "Notation", width: 80, widget: "rating", sortOn: (t) => t.rating, sortKind: "number" },
    { key: "duration", label: "Durée", width: 48, align: "right", numeric: true, value: (t) => formatDuration(t.duration), sortOn: (t) => t.duration, sortKind: "number" },
    { key: "track_number", label: "N° piste", width: 48, align: "right", numeric: true, value: (t) => (t.track_number ? String(t.track_number) : null), sortOn: (t) => t.track_number, sortKind: "number" },
    { key: "disc_number", label: "N° disque", width: 48, align: "right", numeric: true, value: (t) => (t.disc_number ? String(t.disc_number) : null), sortOn: (t) => t.disc_number, sortKind: "number" },
    { key: "play_count", label: "Écoutes", width: 56, align: "right", numeric: true, value: (t) => (t.play_count ? String(t.play_count) : null), sortOn: (t) => t.play_count || null, sortKind: "number" },
    { key: "last_played_at", label: "Dernière écoute", width: 96, numeric: true, value: (t) => date(t.last_played_at), sortOn: (t) => instant(t.last_played_at), sortKind: "number" },
    { key: "created_at", label: "Ajouté le", width: 96, numeric: true, value: (t) => date(t.created_at), sortOn: (t) => instant(t.created_at), sortKind: "number" },
    { key: "quality", label: "Qualité", width: 140, widget: "quality",
      value: (t) => `${get(tr)(`tracks_view.${trackTier(t.audio_format, t.bits_per_sample, t.sample_rate)}`)} · ${formatCourt(t.audio_format, t.bits_per_sample, t.sample_rate)}`,
      sortOn: (t) => (t.bits_per_sample ?? 0) * 1e6 + (t.sample_rate ?? 0), sortKind: "number" },
    { key: "audio_format", label: "Format", width: 64, value: (t) => t.audio_format },
    { key: "extension", label: "Extension", width: 64, value: (t) => t.extension },
    { key: "bitrate", label: "Débit", width: 80, align: "right", numeric: true, value: (t) => (t.bitrate ? formatBitrate(t.bitrate) : null), sortOn: (t) => t.bitrate, sortKind: "number" },
    { key: "sample_rate", label: "Fréquence", width: 80, align: "right", numeric: true, value: (t) => formatRate(t.sample_rate), sortOn: (t) => t.sample_rate, sortKind: "number" },
    { key: "bits_per_sample", label: "Bits", width: 48, align: "right", numeric: true, value: (t) => (t.bits_per_sample ? `${t.bits_per_sample} bit` : null), sortOn: (t) => t.bits_per_sample, sortKind: "number" },
    { key: "channels", label: "Canaux", width: 64, value: (t) => (t.channels ? formatChannels(t.channels) : null), sortOn: (t) => t.channels, sortKind: "number" },
    { key: "file_size", label: "Taille", width: 80, align: "right", numeric: true, value: (t) => ((t.file_size ?? t.size) ? formatSize(t.file_size ?? t.size) : null), sortOn: (t) => t.file_size ?? t.size, sortKind: "number" },
    { key: "filename", label: "Nom de fichier", width: 208, value: (t) => t.filename },
    { key: "path", label: "Chemin", width: 288, value: (t) => t.path },
];

/** Tags déjà servis par une colonne bâtie : les proposer deux fois embrouillerait le choix. */
const TAGS_DEJA_COUVERTS = new Set(["title", "artist", "album", "album_artist", "year", "genre", "track_number", "disc_number", "duration"]);

/** Intitulés de repli des champs nommés (traduits par `columns.tag.<clé>`). */
const INTITULES: Record<string, string> = {
    comment: "Commentaire", composer: "Compositeur", copyright: "Copyright", encoded_by: "Encodé par",
    encoding_settings: "Réglages d'encodage", bpm: "BPM", language: "Langue", publisher: "Éditeur",
    original_artist: "Artiste original", conductor: "Chef d'orchestre", lyricist: "Parolier", remix_artist: "Remixeur",
    arranged_by: "Arrangé par", interpreted_by: "Interprété par", mood: "Ambiance", isrc: "ISRC", subtitle: "Sous-titre",
    key: "Tonalité", compilation: "Compilation", media_type: "Support", part_of_set: "Partie de coffret", total_discs: "Nombre de disques",
};

/** Rend lisible une clé de tag ; `traduire` fourni, l'intitulé connu est traduit. */
export function tagTitle(cle: string, traduire?: (k: string) => string): string {
    if (cle.startsWith("custom:")) return cle.slice("custom:".length);
    if (traduire && INTITULES[cle]) {
        const traduit = traduire(`columns.tag.${cle}`);
        if (traduit !== `columns.tag.${cle}`) return traduit;
    }
    return INTITULES[cle] ?? cle.replace(/_/g, " ");
}

/** Intitulé affiché d'une colonne, traduit au rendu ; repli sur `label`. */
export function columnLabel(col: TrackColumn, traduire: (k: string) => string): string {
    if (col.key.startsWith("tag:")) return tagTitle(col.key.slice("tag:".length), traduire);
    const cle = `columns.${col.key}`;
    const traduit = traduire(cle);
    return traduit === cle ? col.label : traduit;
}

/** La colonne d'un tag recensé. */
export function tagColumn(cle: string): TrackColumn {
    return { key: `tag:${cle}`, label: tagTitle(cle), width: 128, value: (t) => tagValue(t, cle) };
}

export function isOfferableTag(cle: string): boolean {
    return !TAGS_DEJA_COUVERTS.has(cle);
}

// ─── Résolution ───

const PAR_CLE = new Map(COLONNES_FIXES.map((c) => [c.key, c]));

/** Colonnes affichées par défaut : la mise en page d'origine. */
export const COLONNES_PAR_DEFAUT = ["index", "cover", "title", "artist", "album", "rating", "duration"];

/** Des clés enregistrées aux colonnes ; une clé inconnue (tag disparu) est ignorée sans bruit. */
export function resolveColumns(cles: string[]): TrackColumn[] {
    const sortie: TrackColumn[] = [];
    for (const cle of cles) {
        if (cle.startsWith("tag:")) sortie.push(tagColumn(cle.slice("tag:".length)));
        else {
            const c = PAR_CLE.get(cle);
            if (c) sortie.push(c);
        }
    }
    return sortie;
}

/** Colonne d'une clé de tri, même non affichée (retirer une colonne ne casse pas le tri). */
function sortColumn(cle: string): TrackColumn | null {
    if (cle.startsWith("tag:")) return tagColumn(cle.slice("tag:".length));
    return PAR_CLE.get(cle) ?? null;
}

/** Range une liste en mémoire ; rend un nouveau tableau (l'ordre du disque reste disponible). */
export function sortTracks(tracks: TrackListRow[], cle: string | null, dir: SortDir): TrackListRow[] {
    if (!cle) return tracks;
    const col = sortColumn(cle);
    if (!col) return tracks;
    return [...tracks].sort(comparateur(col, dir));
}

/** Tant que la liste n'a jamais été personnalisée : la maquette, la qualité plutôt que l'artiste. */
export const COLONNES_MAQUETTE = ["index", "cover", "title", "album", "quality", "rating", "duration"];
export function shownKeys(brut: string | undefined): string[] {
    const liste = readColumns(brut);
    return liste.join() === COLONNES_PAR_DEFAUT.join() ? COLONNES_MAQUETTE : liste;
}

/** Colonnes qui étaient écrites en dur avant d'entrer dans le registre. */
const STRUCTURELLES = ["index", "cover", "title"];

/** Lit la liste enregistrée, en retombant sur la mise en page d'origine. */
export function readColumns(brut: string | undefined): string[] {
    if (!brut) return COLONNES_PAR_DEFAUT;
    let liste: string[];
    try {
        const v = JSON.parse(brut);
        if (!Array.isArray(v) || !v.every((x) => typeof x === "string")) return COLONNES_PAR_DEFAUT;
        liste = v;
    } catch {
        return COLONNES_PAR_DEFAUT;
    }
    // Une liste d'avant le registre ne parle ni du numéro, ni de la pochette, ni du titre : on les remet.
    if (!liste.some((c) => STRUCTURELLES.includes(c))) return [...STRUCTURELLES, ...liste];
    return liste;
}

// ─── Largeurs réglées ───

export const LARGEUR_MIN = 32;
export const LARGEUR_MAX = 600;
/** Le titre peut aller bien plus loin que les autres colonnes. */
export const LARGEUR_MAX_SOUPLE = 1600;

export function readWidths(brut: string | undefined): Record<string, number> {
    if (!brut) return {};
    try {
        const v = JSON.parse(brut);
        if (!v || typeof v !== "object" || Array.isArray(v)) return {};
        const sortie: Record<string, number> = {};
        for (const [cle, val] of Object.entries(v)) {
            // Une valeur aberrante est écartée plutôt que de rendre une colonne inatteignable.
            if (typeof val === "number" && val >= LARGEUR_MIN && val <= LARGEUR_MAX_SOUPLE) sortie[cle] = val;
        }
        return sortie;
    } catch {
        return {};
    }
}

export function widthOf(col: TrackColumn, reglees: Record<string, number>): number {
    return reglees[col.key] ?? col.width;
}

/** Une largeur réglée à la main l'emporte : la colonne souple devient fixe. */
export function isFlexible(col: TrackColumn, reglees: Record<string, number>): boolean {
    return Boolean(col.flexible) && reglees[col.key] === undefined;
}

/**
 * Largeur qu'il faudrait pour ne rien tronquer, mesurée au canevas sur toutes les
 * valeurs : les lignes hors cadre (`content-visibility`) n'ont pas de mise en page.
 */
let canevas: HTMLCanvasElement | null = null;

export function fittedWidth(col: TrackColumn, tracks: TrackListRow[], police = "13px 'Figtree Variable', system-ui, sans-serif"): number {
    if (col.widget && col.widget !== "title") return col.width;
    if (typeof document === "undefined") return col.width;
    canevas ??= document.createElement("canvas");
    const ctx = canevas.getContext("2d");
    if (!ctx) return col.width;
    ctx.font = police;
    // L'intitulé compte : sinon l'en-tête afficherait « Dernière éc… ».
    let large = ctx.measureText(columnLabel(col, get(tr))).width;
    const lire = col.value ?? ((t: TrackListRow) => (col.widget === "title" ? t.title : null));
    for (const t of tracks) {
        const texte = lire(t);
        if (!texte) continue;
        const w = ctx.measureText(texte).width;
        if (w > large) large = w;
    }
    // Marge intérieure et flèche de tri, que la mesure du texte ignore.
    return Math.min(LARGEUR_MAX, Math.max(LARGEUR_MIN, Math.ceil(large) + 28));
}
