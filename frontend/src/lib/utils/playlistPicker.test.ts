import { describe, expect, it } from "vitest";

import { playlistGroups } from "./playlistPicker.ts";

const NAMES = ["Soirée", "Pour la route", "Jazz du soir", "Grunge", "Sport", "Années 80", "Concentration", "Été", "Route de nuit", "Piano"];
const make = (count: number) =>
    NAMES.slice(0, count).map((name, i) => ({
        id: i + 1,
        name,
        created_at: "2026-01-01 10:00:00",
        updated_at: name === "Grunge" ? "2026-12-31 10:00:00" : null,
    }));
const ids = (count: number, query = "") => playlistGroups(make(count), query).map((g) => g.playlists.map((p) => p.id));

describe("playlistGroups", () => {
    it("keeps a few playlists in their order, in one group", () => {
        expect(ids(7)).toEqual([[1, 2, 3, 4, 5, 6, 7]]);
        expect(ids(7, "rou")).toEqual([[1, 2, 3, 4, 5, 6, 7]]);
    });

    it("puts the last used first when there are many", () => {
        expect(ids(10)).toEqual([[4, 1, 2], [3, 5, 6, 7, 8, 9, 10]]);
    });

    it("finds a name whatever its case and accents", () => {
        expect(ids(10, " ROU ")).toEqual([[2, 9]]);
        expect(ids(10, "ete")).toEqual([[8]]);
        expect(ids(10, "zzz")).toEqual([[]]);
    });
});
