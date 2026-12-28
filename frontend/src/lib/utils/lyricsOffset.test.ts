import { describe, expect, it } from "vitest";
import { roundedOffset, seekTarget, shownPosition } from "./lyricsOffset";

describe("roundedOffset", () => {
    it("tombe sur un pas de 50 ms, entre -2 et +2 s", () => {
        expect([12, 130, -74, 9000, -9000, Number.NaN].map(roundedOffset)).toEqual([0, 150, -50, 2000, -2000, 0]);
    });
});

describe("shownPosition", () => {
    it("positif, retarde les paroles ; négatif, les avance", () => {
        expect(shownPosition(10, 500, null)).toBe(9.5);
        expect(shownPosition(10, -500, null)).toBe(10.5);
    });

    it("une ligne cliquée s'allume tout de suite et s'entend depuis son début", () => {
        for (const offset of [500, -500, 0]) {
            const at = 20;
            expect(shownPosition(seekTarget(at, offset), offset, at)).toBe(at);
        }
        expect(seekTarget(20, 500)).toBe(20);
        expect(seekTarget(20, -500)).toBe(19.5);
        expect(seekTarget(0.2, -500)).toBe(0);
    });

    it("revenir en arrière oublie la ligne cliquée", () => {
        expect(shownPosition(5, 500, 20)).toBe(4.5);
    });
});
