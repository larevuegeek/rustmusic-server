// Textes affichés à partir des tags (repris de la 0.4, helper/tools/stringTools).

/** Nom du fichier sans extension : « /a/b/A5.Remedy.dff » → « A5.Remedy ». */
export function fileStem(path: string | null | undefined): string {
    if (!path) return "";
    const last = path.replace(/\\/g, "/").split("/").pop() ?? "";
    const dot = last.lastIndexOf(".");
    return dot > 0 ? last.slice(0, dot) : last;
}

/** Le titre du tag, sinon le nom du fichier (DSF/DFF sans ID3), sinon « Inconnu ». */
export function displayTitle(title: string | null | undefined, path: string | null | undefined, unknownLabel: string): string {
    return title?.trim() || fileStem(path) || unknownLabel;
}

/** « Dido; Dido » → « Dido » : les tags multiples, dédoublonnés et joints. */
export function readableArtists(value: string | null | undefined): string | null {
    const names = [...new Set((value ?? "").split(";").map((n) => n.trim()).filter(Boolean))];
    return names.length > 0 ? names.join(", ") : null;
}

/** Une teinte stable (0–359) pour un texte : même album, même couleur. */
export function hue(text: string | null | undefined): number {
    let h = 0;
    for (const c of text ?? "") h = (h * 31 + c.charCodeAt(0)) >>> 0;
    return h % 360;
}

/** Texte comparé par les recherches : minuscules, apostrophes courbes ramenées à « ' » (#95). */
export function searchFold(text: string | null | undefined): string {
    return (text ?? "").toLowerCase().replace(/[’‘ʼ`´]/g, "'");
}
