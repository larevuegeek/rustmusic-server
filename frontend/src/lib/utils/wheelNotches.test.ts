import { describe, expect, it } from "vitest";
import { WheelNotches } from "./wheelNotches";

const wheel = (deltaY: number, more = {}) => ({ deltaX: 0, deltaY, deltaMode: 0, shiftKey: false, ...more });

describe("WheelNotches", () => {
    it("un cran de souris vaut 5 %, 1 % avec Maj", () => {
        const w = new WheelNotches();
        expect([w.volume(wheel(-100)), w.volume(wheel(120)), w.volume(wheel(-3, { deltaMode: 1 }))]).toEqual([5, -5, 5]);
        expect(w.volume(wheel(-100, { shiftKey: true }))).toBe(1);
        expect(w.volume(wheel(0, { deltaX: 100, shiftKey: true }))).toBe(-1);
    });

    it("un pavé tactile avance par petits pas, et repart de zéro en changeant de sens", () => {
        const w = new WheelNotches();
        expect([-12, -12, -12, -12].map((d) => w.volume(wheel(d)))).toEqual([0, 0, 5, 0]);
        expect([12, 12, 12].map((d) => w.volume(wheel(d)))).toEqual([0, 0, -5]);
    });
});
