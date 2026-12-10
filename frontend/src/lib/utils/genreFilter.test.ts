import { describe, expect, it } from "vitest";
import type { GenreView } from "$lib/types/response/library";
import { activeFilters, decadeColumns, formatCounts, genresQuery, highlight, keptTracks, matchesFilters, NO_GENRE_FILTERS, readFilters, searchGenres, sizeSteps, tierCounts, trackKept, writeFilters } from "./genreFilter";
import type { TrackListRow } from "$lib/types/response/library";

type Combo = NonNullable<GenreView["combos"]>[number];
// Un genre décrit par ses combinaisons (décennie, niveau, format, titres) ; le reste en découle.
const g = (name: string, combos: Combo[]): GenreView => ({
    name, total_tracks: combos.reduce((s, c) => s + c[3], 0), total_albums: 1, covers: [], top_artists: [], last_played_at: null,
    decades: [...new Set(combos.map((c) => c[0]).filter((d): d is number => d != null))],
    tiers: [...new Set(combos.map((c) => c[1]).filter((t) => t != null))] as GenreView["tiers"],
    formats: [...new Set(combos.map((c) => c[2]).filter((f): f is string => f != null))],
    combos,
});
const rock = g("Rock", [[1970, "cd", "FLAC", 700], [1990, "standard", "MP3", 500]]);
const jazz = g("Jazz", [[1950, "hires", "FLAC", 30], [1960, "hires", "FLAC", 10]]);
const electro = g("Électro", [[2010, "standard", "MP3", 200], [2010, "standard", "AAC", 100]]);

describe("matchesFilters", () => {
    it("taille, décennies, qualité et formats se cumulent ; plusieurs choix d'un même filtre s'additionnent", () => {
        expect([rock, jazz, electro].filter((x) => matchesFilters(x, { ...NO_GENRE_FILTERS, min: 250 }))).toEqual([rock, electro]);
        expect([rock, jazz, electro].filter((x) => matchesFilters(x, { ...NO_GENRE_FILTERS, decades: [0, 2010] }))).toEqual([jazz, electro]);
        expect([rock, jazz, electro].filter((x) => matchesFilters(x, { ...NO_GENRE_FILTERS, formats: ["AAC"] }))).toEqual([electro]);
        // Chaque filtre doit passer sur les mêmes titres : Rock n'a pas de CD des années 90.
        expect([rock, jazz, electro].filter((x) => matchesFilters(x, { min: 50, decades: [1990], tiers: ["cd"], formats: ["FLAC"] }))).toEqual([]);
        expect([rock, jazz, electro].filter((x) => matchesFilters(x, { min: 50, decades: [1970], tiers: ["cd"], formats: ["FLAC"] }))).toEqual([rock]);
        // La taille compte les titres retenus : Jazz n'a que 10 titres des années 60.
        expect(keptTracks(jazz, { ...NO_GENRE_FILTERS, decades: [1960] })).toBe(10);
        expect(matchesFilters(jazz, { ...NO_GENRE_FILTERS, decades: [1960], min: 25 })).toBe(false);
        expect(activeFilters({ min: 50, decades: [1990, 2000], tiers: ["cd"], formats: ["MP3"] })).toBe(5);
        expect(activeFilters(NO_GENRE_FILTERS)).toBe(0);
    });

    it("les crans du curseur s'arrêtent au genre le plus fourni", () => {
        expect(sizeSteps(1200)).toEqual([1, 5, 10, 25, 50, 100, 250, 500, 1000]);
        expect(sizeSteps(60)).toEqual([1, 5, 10, 25, 50]);
        expect(sizeSteps(1)).toEqual([1]);
    });
});

describe("adresse et fiche d'un genre", () => {
    it("lit et écrit les filtres, ignore les valeurs inconnues", () => {
        const f = readFilters(new URLSearchParams("decades=1960,1965,0,x&tiers=cd,nope&formats=flac,M P3&min=50"));
        expect(f).toEqual({ min: 50, decades: [0, 1960], tiers: ["cd"], formats: ["FLAC"] });
        expect(writeFilters(new URLSearchParams("vue=albums"), f).toString()).toBe("vue=albums&decades=0%2C1960&tiers=cd&formats=FLAC&min=50");
        expect(genresQuery(f)).toBe("?decades=0%2C1960&tiers=cd&formats=FLAC");
        expect(genresQuery({ ...NO_GENRE_FILTERS, min: 50 })).toBe("");
    });

    it("un titre : l'année de l'album d'abord, puis la sienne", () => {
        const x = { year: "1994", audio_format: "flac", bits_per_sample: 16, sample_rate: 44100, bitrate: 900 } as TrackListRow;
        const f = { ...NO_GENRE_FILTERS, decades: [1960], tiers: ["cd" as const], formats: ["FLAC"] };
        expect(trackKept(x, f, 1967)).toBe(true);
        expect(trackKept(x, f, null)).toBe(false);
        expect(trackKept({ ...x, audio_format: "MP3", bitrate: 320 }, f, 1967)).toBe(false);
    });
});

describe("décennies, qualité et formats", () => {
    it("regroupe avant 1960 et compte les genres", () => {
        expect(decadeColumns([rock, jazz, electro])).toEqual([
            { key: 0, count: 1 }, { key: 1960, count: 1 }, { key: 1970, count: 1 }, { key: 1990, count: 1 }, { key: 2010, count: 1 },
        ]);
        expect(tierCounts([rock, jazz, electro])).toEqual({ dsd: 0, hires: 1, cd: 1, high: 0, standard: 2 });
        expect(formatCounts([rock, jazz, electro])).toEqual([{ key: "FLAC", count: 2 }, { key: "MP3", count: 2 }, { key: "AAC", count: 1 }]);
    });
});

describe("recherche", () => {
    it("sans casse ni accents, les plus fournis d'abord, surlignée", () => {
        expect(searchGenres([jazz, rock, electro], "ELECTRO").map((x) => x.name)).toEqual(["Électro"]);
        expect(searchGenres([jazz, electro, rock], "").map((x) => x.name)).toEqual(["Rock", "Électro", "Jazz"]);
        expect(highlight("Hard Rock", "ro")).toEqual([{ text: "Hard ", hit: false }, { text: "Ro", hit: true }, { text: "ck", hit: false }]);
        expect(highlight("Électro", "elec")).toEqual([{ text: "Élec", hit: true }, { text: "tro", hit: false }]);
    });
});
