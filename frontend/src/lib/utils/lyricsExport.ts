// Paroles hors de l'application : texte brut à télécharger, page à imprimer (karaoké…).
import { parseLrc } from "$lib/utils/lrc";

type LyricsSource = { plain: string | null; synced: string | null };

/** Le texte des paroles, sans horodatage ; strophes séparées par une ligne vide. */
export function lyricsText(l: LyricsSource): string {
    const raw = l.plain?.trim() ? l.plain : parseLrc(l.synced).map((x) => x.text).join("\n");
    return raw
        .replace(/\r\n?/g, "\n")
        .split("\n")
        .map((s) => s.trim())
        .join("\n")
        .replace(/\n{3,}/g, "\n\n")
        .trim();
}

/** « Artiste - Titre.txt », sans les caractères refusés par les systèmes de fichiers. */
export function lyricsFileName(artist: string | null | undefined, title: string | null | undefined, ext = "txt"): string {
    const base = [artist, title].filter((s) => s?.trim()).join(" - ") || "lyrics";
    // eslint-disable-next-line no-control-regex
    return `${base.replace(/[<>:"/\\|?*\u0000-\u001f]/g, "_").trim().slice(0, 180)}.${ext}`;
}

/** Enregistre le texte dans le dossier de téléchargement du navigateur. */
export function downloadText(name: string, text: string): void {
    const url = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }));
    const a = Object.assign(document.createElement("a"), { href: url, download: name });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export type PrintOptions = {
    /** Taille du texte des paroles, en points. */
    fontSize: number;
    align: "left" | "center";
    columns: 1 | 2;
    showTitle: boolean;
    showAlbum: boolean;
    showCover: boolean;
};

export const PRINT_DEFAULTS: PrintOptions = { fontSize: 16, align: "center", columns: 1, showTitle: true, showAlbum: true, showCover: true };

export type PrintData = {
    text: string;
    title: string | null;
    artist: string | null;
    album: string | null;
    year: string | null;
    /** Adresse de la pochette, ou rien. */
    cover: string | null;
};

const escape = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** La page à imprimer, document HTML complet ; `preview` pose à l'écran les marges de la feuille. */
export function printHtml(o: PrintOptions, d: PrintData, preview = false): string {
    const stanzas = d.text
        .split(/\n\s*\n/)
        .map((s) => `<p>${escape(s).replace(/\n/g, "<br>")}</p>`)
        .join("");
    const albumLine = [d.album, d.year].filter(Boolean).map((s) => escape(s!)).join(" · ");
    const head = [
        o.showCover && d.cover ? `<img class="cover" src="${escape(d.cover)}" alt="">` : "",
        o.showTitle && d.title ? `<h1>${escape(d.title)}</h1>` : "",
        o.showTitle && d.artist ? `<div class="artist">${escape(d.artist)}</div>` : "",
        o.showAlbum && albumLine ? `<div class="album">${albumLine}</div>` : "",
    ].join("");
    return `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${escape(d.title ?? "")}</title><style>
@page { margin: 15mm; }
* { box-sizing: border-box; }
html, body { margin: 0; background: #fff; color: #111; }
body { font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; text-align: ${o.align}; }
header { margin-bottom: 8mm; }
.cover { width: 45mm; height: 45mm; object-fit: cover; border-radius: 3mm; margin-bottom: 4mm; }
h1 { font-size: ${Math.round(o.fontSize * 1.6)}pt; margin: 0 0 1.5mm; line-height: 1.15; }
.artist { font-size: ${Math.round(o.fontSize * 1.05)}pt; font-weight: 600; color: #333; }
.album { font-size: ${Math.round(o.fontSize * 0.8)}pt; color: #666; margin-top: 1mm; }
main { font-size: ${o.fontSize}pt; line-height: 1.45; column-count: ${o.columns}; column-gap: 12mm; }
p { margin: 0 0 1em; break-inside: avoid; }${preview ? "\nbody { padding: 15mm; }" : ""}
</style></head><body>${head ? `<header>${head}</header>` : ""}<main>${stanzas}</main></body></html>`;
}

/** Imprime la page dans un cadre caché (la pochette chargée avant l'impression). */
export function printPage(html: string): void {
    const frame = Object.assign(document.createElement("iframe"), { srcdoc: html, title: "print" });
    frame.style.cssText = "position:fixed;right:0;bottom:0;width:0;height:0;border:0";
    frame.onload = () => {
        const win = frame.contentWindow;
        if (!win) return frame.remove();
        win.onafterprint = () => setTimeout(() => frame.remove(), 100);
        win.focus();
        win.print();
        // Navigateurs sans afterprint : le cadre part quand même.
        setTimeout(() => frame.isConnected && frame.remove(), 60_000);
    };
    document.body.append(frame);
}
