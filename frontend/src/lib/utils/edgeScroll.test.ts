import { describe, expect, it } from "vitest";
import { edgeSpeed } from "./edgeScroll";

describe("edgeSpeed", () => {
    it("accélère vers le bord, au plus vite au-delà, et s'arrête au milieu", () => {
        expect(edgeSpeed(300, 0, 600)).toBe(0);
        expect(edgeSpeed(24, 0, 600)).toBe(-8);
        expect(edgeSpeed(576, 0, 600)).toBe(8);
        expect([edgeSpeed(-50, 0, 600), edgeSpeed(900, 0, 600)]).toEqual([-16, 16]);
    });

    it("garde un milieu immobile dans une petite liste", () => {
        expect(edgeSpeed(50, 0, 100)).toBe(0);
    });
});
