import { describe, expect, it } from "vitest";
import { lyricsFileName, lyricsText, printHtml, PRINT_DEFAULTS } from "./lyricsExport";

describe("lyricsText", () => {
    it("prend le texte brut quand il y en a", () => {
        expect(lyricsText({ plain: "  a\r\nb\n\n\n\nc ", synced: "[00:01.00]x" })).toBe("a\nb\n\nc");
    });
    it("sinon retire les horodatages du LRC, strophes gardées", () => {
        expect(lyricsText({ plain: null, synced: "[ar:X]\n[00:01.00]un\n[00:02.00]\n[00:03.00]deux" })).toBe("un\n\ndeux");
    });
});

describe("lyricsFileName", () => {
    it("artiste - titre, caractères interdits remplacés", () => {
        expect(lyricsFileName("AC/DC", 'What? "Live"')).toBe("AC_DC - What_ _Live_.txt");
        expect(lyricsFileName(null, "")).toBe("lyrics.txt");
    });
});

describe("printHtml", () => {
    const data = { text: "a <b>\nc\n\nd", title: "T&T", artist: "A", album: "Al", year: "1999", cover: "/api/covers?path=x" };
    it("échappe le texte et coupe en strophes", () => {
        const html = printHtml(PRINT_DEFAULTS, data);
        expect(html).toContain("<p>a &#60;b&#62;<br>c</p><p>d</p>");
        expect(html).toContain("<h1>T&#38;T</h1>");
        expect(html).toContain("Al · 1999");
        expect(html).toContain('<img class="cover"');
    });
    it("n'affiche que ce qui est coché", () => {
        const html = printHtml({ ...PRINT_DEFAULTS, showTitle: false, showAlbum: false, showCover: false, columns: 2 }, data);
        expect(html).not.toContain("<header>");
        expect(html).toContain("column-count: 2");
    });
});
