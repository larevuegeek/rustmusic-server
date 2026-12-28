import { describe, expect, it } from "vitest";
import { lyricsFileShown, lyricsSourceShown, parseLrc } from "./lrc";

describe("lyricsFileShown", () => {
    it("nomme le fichier des mots quand ils s'affichent, sinon celui des lignes", () => {
        const both = { lines_file: "lrc", words_file: "lyricsfile.yaml" };
        expect(lyricsFileShown(both, true)).toBe("lyricsfile.yaml");
        expect(lyricsFileShown(both, false)).toBe("lrc");
    });

    it("se rabat sur les lignes, et ne nomme rien hors fichier posé à côté", () => {
        expect(lyricsFileShown({ lines_file: "lrc" }, true)).toBe("lrc");
        expect(lyricsFileShown({ words_file: "lyricsfile.yaml" }, false)).toBeNull();
        expect(lyricsFileShown({}, true)).toBeNull();
    });

    it("mots de LRCLIB sur les lignes d'un .lrc : LRCLIB pour les mots, le .lrc pour les lignes", () => {
        const l = { source: "sidecar", lines_file: "lrc", words_online: true };
        expect([lyricsFileShown(l, true), lyricsSourceShown(l, true)]).toEqual([null, "lrclib"]);
        expect([lyricsFileShown(l, false), lyricsSourceShown(l, false)]).toEqual(["lrc", "sidecar"]);
    });
});

describe("[offset:]", () => {
    const times = (lrc: string) => parseLrc(lrc).map((l) => l.time);

    it("positif, avance les paroles ; négatif, les retarde", () => {
        expect(times("[offset:+250]\n[00:01.00]a\n[01:05.50]b")).toEqual([0.75, 65.25]);
        expect(times("[offset:-500]\n[00:01.00]a")).toEqual([1.5]);
    });

    it("vaut pour tout le fichier où qu'il soit, sans passer avant le début", () => {
        expect(times("[00:01.00]a\n[offset: 500 ]\n[00:02.00]b")).toEqual([0.5, 1.5]);
        expect(times("[offset:5000]\n[00:01.00]a")).toEqual([0]);
        expect(times("[offset:]\n[00:01.00]a")).toEqual([1]);
    });
});
