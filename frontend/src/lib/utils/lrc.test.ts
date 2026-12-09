import { describe, expect, it } from "vitest";
import { lyricsFileShown } from "./lrc";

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
});
