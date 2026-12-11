import { describe, expect, it } from "vitest";

import { activeLine, parseLrc } from "$lib/utils/lrc";
import { displayTitle, fileStem, hue, readableArtists, searchFold } from "$lib/utils/text";

describe("fileStem / displayTitle", () => {
    it("nom du fichier sans extension, séparateurs Windows compris", () => {
        expect(fileStem("/a/b/A5.Remedy.dff")).toBe("A5.Remedy");
        expect(fileStem("C:\\Musique\\01 Intro.flac")).toBe("01 Intro");
        expect(fileStem(".hidden")).toBe(".hidden");
        expect(fileStem(null)).toBe("");
    });

    it("titre du tag, sinon nom du fichier, sinon libellé inconnu", () => {
        expect(displayTitle("  Song ", "/x/y.flac", "Inconnu")).toBe("Song");
        expect(displayTitle("   ", "/x/y.flac", "Inconnu")).toBe("y");
        expect(displayTitle(null, null, "Inconnu")).toBe("Inconnu");
    });
});

describe("readableArtists", () => {
    it("dédoublonne et joint les tags multiples", () => {
        expect(readableArtists("Dido; Dido")).toBe("Dido");
        expect(readableArtists("A;B ; ;A")).toBe("A, B");
        expect(readableArtists("")).toBeNull();
        expect(readableArtists(null)).toBeNull();
    });
});

describe("hue", () => {
    it("stable et dans 0–359", () => {
        expect(hue("Abbey Road")).toBe(hue("Abbey Road"));
        expect(hue(null)).toBe(0);
        for (const s of ["a", "Kind of Blue", "€ ünïcödé"]) {
            expect(hue(s)).toBeGreaterThanOrEqual(0);
            expect(hue(s)).toBeLessThan(360);
        }
    });
});

describe("parseLrc / activeLine", () => {
    const lrc = "[ar:Artiste]\n[00:12.50]Deux\n[00:01.00][01:00.00]Un et refrain\nsans horodatage\n[00:30:25]Trois";

    it("trie les lignes, une par horodatage", () => {
        expect(parseLrc(lrc)).toEqual([
            { time: 1, text: "Un et refrain" },
            { time: 12.5, text: "Deux" },
            { time: 30.25, text: "Trois" },
            { time: 60, text: "Un et refrain" },
        ]);
        expect(parseLrc(null)).toEqual([]);
    });

    it("la ligne chantée à une position (avec 0,2 s d'avance)", () => {
        const lines = parseLrc(lrc);
        expect(activeLine(lines, 0)).toBe(-1);
        expect(activeLine(lines, 0.85)).toBe(0);
        expect(activeLine(lines, 12.4)).toBe(1);
        expect(activeLine(lines, 45)).toBe(2);
        expect(activeLine(lines, 600)).toBe(3);
    });
});

describe("searchFold", () => {
    it("apostrophe droite ou courbe, même texte cherché (#95)", () => {
        expect(searchFold("D’Angelo")).toBe(searchFold("d'angelo"));
        expect(searchFold(null)).toBe("");
    });
});
