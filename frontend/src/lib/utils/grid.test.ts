import { describe, expect, it } from "vitest";

import { fitColumns, gridColumns } from "$lib/utils/grid";

describe("fitColumns", () => {
    it("autant de colonnes que la largeur en loge", () => {
        // (1000 + 16) / (200 + 16) = 4,7
        expect(fitColumns(1000, 200, 16)).toBe(4);
        // pile 5 colonnes : 5 × 200 + 4 × 16 = 1064
        expect(fitColumns(1064, 200, 16)).toBe(5);
        expect(fitColumns(1063, 200, 16)).toBe(4);
    });

    it("jamais moins que le plancher", () => {
        expect(fitColumns(100, 200, 16)).toBe(1);
        expect(fitColumns(100, 200, 16, 2)).toBe(2);
    });

    it("largeur nulle ou négative (pas encore mesurée) : le plancher", () => {
        expect(fitColumns(0, 200, 16, 3)).toBe(3);
        expect(fitColumns(-10, 200, 16)).toBe(1);
    });
});

describe("gridColumns", () => {
    it("colonnes égales", () => {
        expect(gridColumns(3)).toBe("repeat(3, minmax(0, 1fr))");
    });
});
