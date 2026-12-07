import { describe, expect, it } from "vitest";

import { ONGLETS_PAR_DEFAUT, moveTab, readTabs, resolveTabs, toggleTab } from "$lib/config/libraryLayout";

describe("sections de la bibliothèque", () => {
    it("l'ordre choisi est gardé, les clés inconnues et les doublons écartés", () => {
        expect(readTabs('["genres","tracks","stats","genres","albums"]')).toEqual(["genres", "tracks", "albums"]);
        expect(resolveTabs(["genres", "tracks"]).map((o) => o.key)).toEqual(["genres", "tracks"]);
    });

    it("un réglage abîmé retombe sur le défaut", () => {
        for (const brut of [undefined, "", "pas du json", "{}", "[]", '["stats"]']) {
            expect(readTabs(brut)).toEqual(ONGLETS_PAR_DEFAUT);
        }
    });

    it("une section recochée revient à sa place de référence, dans l'ordre choisi", () => {
        // Albums suit Artistes dans l'ordre de référence : il se place juste après.
        expect(toggleTab(["genres", "artists", "tracks"], "albums")).toEqual(["genres", "artists", "albums", "tracks"]);
        // Rien ne la précède : en tête.
        expect(toggleTab(["genres", "folders"], "tracks")).toEqual(["tracks", "genres", "folders"]);
        expect(toggleTab(["genres", "tracks"], "genres")).toEqual(["tracks"]);
        // La dernière ne se décoche pas.
        expect(toggleTab(["tracks"], "tracks")).toBeNull();
    });

    it("déplacer une section", () => {
        expect(moveTab(["tracks", "artists", "albums"], 0, 2)).toEqual(["artists", "albums", "tracks"]);
        expect(moveTab(["tracks", "artists", "albums"], 2, 0)).toEqual(["albums", "tracks", "artists"]);
        expect(moveTab(["tracks", "artists"], 0, 5)).toEqual(["tracks", "artists"]);
    });
});
