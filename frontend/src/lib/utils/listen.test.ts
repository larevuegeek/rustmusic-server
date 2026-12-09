import { describe, expect, it } from "vitest";
import { playCountAt, scrobbleAt } from "./listen";

describe("playCountAt", () => {
    it("auto : après une minute, ou à la moitié d'un morceau court", () => {
        expect(playCountAt(300, "auto")).toBe(60);
        expect(playCountAt(80, "auto")).toBe(40);
    });

    it("suit le pourcentage choisi", () => {
        expect(playCountAt(200, "90")).toBe(180);
        expect(playCountAt(200, "25")).toBe(50);
    });

    it("sans durée connue, rien avant la fin", () => {
        expect(playCountAt(0, "50")).toBeNull();
        expect(playCountAt(Number.NaN, "auto")).toBeNull();
    });
});

describe("scrobbleAt", () => {
    it("moitié du morceau ou 4 min, rien sous 30 s, quel que soit le réglage du compteur", () => {
        expect(scrobbleAt(200)).toBe(100);
        expect(scrobbleAt(900)).toBe(240);
        expect(scrobbleAt(20)).toBeNull();
    });
});
