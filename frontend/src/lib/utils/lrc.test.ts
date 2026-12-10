import { describe, expect, it } from "vitest";
import { lyricsFileShown, lyricsSourceShown } from "./lrc";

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
