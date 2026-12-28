// Paroles synchronisées (LRC), partagées par le panneau des paroles et le mini-lecteur.

export type LrcLine = { time: number; text: string };

/** Balise `[offset:±ms]`, où qu'elle soit dans le fichier ; positive, elle avance les paroles. */
function lrcOffset(lrc: string): number {
    const ms = Number(/^\s*\[offset:\s*([+-]?\d+)\s*\]/im.exec(lrc)?.[1] ?? 0);
    return ms / 1000;
}

/** « [01:23.45] texte » → { time: 83.45, text } ; une ligne à plusieurs horodatages compte plusieurs fois. */
export function parseLrc(lrc: string | null | undefined): LrcLine[] {
    const offset = lrcOffset(lrc ?? "");
    // Au millième : 83.45 - 0.25 ne donne pas 83.2 tout rond.
    const shift = (time: number) => (offset ? Math.max(0, Math.round((time - offset) * 1000) / 1000) : time);
    return (lrc ?? "")
        .split("\n")
        .flatMap((line) => {
            const stamps = [...line.matchAll(/\[(\d+):(\d+(?:[.:]\d+)?)\]/g)];
            const text = line.replace(/\[[^\]]*\]/g, "").trim();
            return stamps.map((m) => ({ time: shift(Number(m[1]) * 60 + Number(m[2].replace(":", "."))), text }));
        })
        .sort((a, b) => a.time - b.time);
}

/** La ligne chantée à `position` (secondes), -1 avant la première. */
export function activeLine(lines: LrcLine[], position: number): number {
    return lines.findLastIndex((l) => l.time <= position + 0.2);
}

/** Le mot chanté à `ms` dans sa ligne : le dernier commencé, -1 avant le premier. */
export function activeWord(words: { start_ms: number }[], ms: number): number {
    return words.findLastIndex((w) => w.start_ms <= ms);
}

/** Fichier réellement lu (son extension) : celui des mots quand ils s'affichent, sinon
 *  celui des lignes ; `null` quand les paroles ne viennent pas d'un fichier à côté. */
export function lyricsFileShown(l: { lines_file?: string; words_file?: string; words_online?: boolean }, words: boolean): string | null {
    // Mots de LRCLIB sur les lignes du fichier : aucun fichier à nommer pour eux.
    if (words && l.words_online) return null;
    return (words ? l.words_file ?? l.lines_file : l.lines_file) ?? null;
}

/** Source affichée : LRCLIB pour des mots venus de là, sur des lignes du fichier. */
export const lyricsSourceShown = (l: { source: string; words_online?: boolean }, words: boolean) => (words && l.words_online ? "lrclib" : l.source);

/** Libellé de la source des paroles (clés de la 0.4). */
export const LYRICS_SOURCES: Record<string, string> = {
    embedded: "mini.src_embedded",
    sidecar: "mini.src_sidecar",
    lrclib: "mini.src_lrclib",
    manual: "mini.src_manual",
    server: "mini.src_server",
};
