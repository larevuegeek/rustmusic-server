import { describe, expect, it } from "vitest";

import {
    artistMatches, comboMatches, countFilters, filtersQuery, genreCounts, matchesGenres, NO_FILTERS, readListFilters, writeListFilters,
    type ListFilters,
} from "$lib/utils/listFilters";
import type { ArtistCombo, TrackCombo } from "$lib/types/response/library";

const f = (x: Partial<ListFilters>): ListFilters => ({ ...NO_FILTERS, ...x });

describe("adresse des filtres", () => {
    it("relit ce qu'elle écrit, genres séparés par « | »", () => {
        const filtres = f({ genres: ["Rock, Pop", "Jazz"], decades: [0, 1990], tiers: ["cd"], formats: ["FLAC"], min: 3, flags: ["no_cover"] });
        const q = filtersQuery(filtres);
        expect(readListFilters(new URLSearchParams(q.slice(1)))).toEqual(filtres);
        expect(filtersQuery(NO_FILTERS)).toBe("");
        expect(countFilters(filtres)).toBe(8);
    });

    it("ignore les valeurs inconnues", () => {
        const r = readListFilters(new URLSearchParams("decades=1995,abc,1980&tiers=cd,nope&formats=M P3,flac&min=-2&flags=x,favorites"));
        expect(r).toEqual(f({ decades: [1980], tiers: ["cd"], formats: ["FLAC"], flags: ["favorites"] }));
    });

    it("comprend les anciens liens", () => {
        expect(readListFilters(new URLSearchParams("genre=__sans__&annee=1990s&quality=hires&missing_cover=1")))
            .toEqual(f({ decades: [1990], tiers: ["hires"], flags: ["untagged", "no_cover"] }));
        expect(readListFilters(new URLSearchParams("genre=Rock&annee=1991")).year).toBe(1991);
        // L'ancien interrupteur « Compilations seulement » devient un type.
        expect(readListFilters(new URLSearchParams("flags=compilations&types=ep,x"))).toEqual(f({ types: ["ep", "compilation"] }));
    });

    it("efface les anciennes clés, sauf demande", () => {
        const p = new URLSearchParams("annee=1991&mode=x");
        expect(writeListFilters(new URLSearchParams(p), f({ genres: ["Rock"] })).toString()).toBe("mode=x&genres=Rock");
        expect(writeListFilters(new URLSearchParams(p), f({}), true).get("annee")).toBe("1991");
    });
});

describe("tests des filtres", () => {
    it("genres sans la casse, et « sans genre »", () => {
        expect(matchesGenres(" rock ", f({ genres: ["Rock"] }))).toBe(true);
        expect(matchesGenres(null, f({ genres: ["Rock"] }))).toBe(false);
        expect(matchesGenres("", f({ flags: ["untagged"] }))).toBe(true);
        expect(matchesGenres("Rock", f({ flags: ["untagged"] }))).toBe(false);
    });

    it("une combinaison de titres passe chaque filtre choisi", () => {
        const c: TrackCombo = { genre: "Rock", decade: 1990, tier: "cd", format: "FLAC", favorite: true, no_cover: false, tracks: 4 };
        expect(comboMatches(c, f({ decades: [1980, 1990], tiers: ["cd"] }))).toBe(true);
        expect(comboMatches(c, f({ formats: ["MP3"] }))).toBe(false);
        expect(comboMatches(c, f({ flags: ["favorites"] }))).toBe(true);
        expect(comboMatches(c, f({ flags: ["no_cover"] }))).toBe(false);
    });

    it("un artiste : taille, portrait, puis un de ses titres", () => {
        const a = { total_albums: 2, thumbnail_path: null };
        const combos: ArtistCombo[] = [[0, 1990, "cd", "FLAC", 3], [null, 2000, "high", "MP3", 1]];
        const avec = { list: combos, genres: ["Rock"] };
        expect(artistMatches(a, f({ min: 3 }), avec)).toBe(false);
        expect(artistMatches(a, f({ min: 3 }), avec, true)).toBe(true);
        expect(artistMatches({ ...a, thumbnail_path: "x" }, f({ flags: ["no_portrait"] }))).toBe(false);
        expect(artistMatches(a, f({ genres: ["rock"], decades: [1990] }), avec)).toBe(true);
        // Les deux filtres doivent tenir sur un même titre.
        expect(artistMatches(a, f({ genres: ["rock"], decades: [2000] }), avec)).toBe(false);
        expect(artistMatches(a, f({ flags: ["untagged"] }), avec)).toBe(true);
        // Sans combinaisons (compositeurs), les filtres de titres sont ignorés.
        expect(artistMatches(a, f({ genres: ["Jazz"] }))).toBe(true);
    });

    it("compte les genres par orthographe la plus fréquente, avec des poids", () => {
        expect(genreCounts(["rock", "Rock", "Rock", "Jazz", null])).toEqual([{ key: "Rock", count: 3 }, { key: "Jazz", count: 1 }]);
        expect(genreCounts(["rock", "Rock"], [5, 1])).toEqual([{ key: "rock", count: 6 }]);
    });
});
