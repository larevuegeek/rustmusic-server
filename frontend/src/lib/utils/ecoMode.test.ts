import { describe, expect, it } from "vitest";
import { ecoSettings, isEco } from "./ecoMode";

describe("mode économe", () => {
    const profile = { now_playing_backdrop: "cover", now_playing_motion: "fade", blurred_backgrounds: "live", eco_mode: "false", visual_effects: "auto" };

    it("s'allume et s'éteint sans toucher aux autres réglages", () => {
        const on = { ...profile, ...ecoSettings(true) };
        expect([isEco(profile), isEco(on)]).toEqual([false, true]);
        expect({ ...on, ...ecoSettings(false) }).toEqual(profile);
    });

    it("reprend les effets « Allégés » d'avant, et s'éteint pour de bon", () => {
        const before = { ...profile, visual_effects: "light" };
        expect(isEco(before)).toBe(true);
        expect(isEco({ ...before, ...ecoSettings(false) })).toBe(false);
    });
});
