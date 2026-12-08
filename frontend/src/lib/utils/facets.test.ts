import { describe, expect, it } from "vitest";

import { NO_GENRE, genreChoices, matchesGenre, matchesYear, trackQuality, trackYear, yearChoices, yearRange } from "$lib/utils/facets";

describe("yearRange", () => {
    it("lit une année ou une décennie", () => {
        expect(yearRange("1991")).toEqual({ from: 1991, to: 1991, decade: false });
        expect(yearRange("1990s")).toEqual({ from: 1990, to: 1999, decade: true });
        expect(yearRange("1995s")).toEqual({ from: 1990, to: 1999, decade: true });
    });
    it("ignore le reste", () => {
        expect(yearRange(null)).toBeNull();
        expect(yearRange("abc")).toBeNull();
        expect(yearRange("91")).toBeNull();
    });
});

describe("matchesYear", () => {
    it("garde les années de la plage, écarte les non datées", () => {
        const r = yearRange("1990s");
        expect(matchesYear(1999, r)).toBe(true);
        expect(matchesYear(2000, r)).toBe(false);
        expect(matchesYear(null, r)).toBe(false);
        expect(matchesYear(null, null)).toBe(true);
    });
    it("lit l'année d'une date complète", () => {
        expect(trackYear({ year: "1991-05-12" })).toBe(1991);
        expect(trackYear({ year: null })).toBeNull();
    });
});

describe("yearChoices", () => {
    it("range les années sous leur décennie, des plus récentes aux plus anciennes", () => {
        expect(yearChoices([1991, 1997, 1991, 2003, null, 1850])).toEqual([
            { decade: 2000, n: 1, years: [[2003, 1]] },
            { decade: 1990, n: 3, years: [[1997, 1], [1991, 2]] },
        ]);
    });
});

describe("genres", () => {
    it("fusionne les casses sous l'orthographe la plus fréquente", () => {
        expect(genreChoices([{ genre: "Rock" }, { genre: "rock" }, { genre: "Rock" }, { genre: "Jazz" }, { genre: null }])).toEqual([["Rock", 3], ["Jazz", 1]]);
    });
    it("compare sans la casse, « sans genre » à part", () => {
        expect(matchesGenre("ROCK", "Rock")).toBe(true);
        expect(matchesGenre(null, NO_GENRE)).toBe(true);
        expect(matchesGenre("Rock", NO_GENRE)).toBe(false);
    });
});

describe("trackQuality", () => {
    const x = (audio_format: string | null, bits_per_sample: number | null, sample_rate: number | null, bitrate: number | null) =>
        trackQuality({ audio_format, bits_per_sample, sample_rate, bitrate });
    it("suit les règles du serveur", () => {
        expect(x("DSF", 1, 2_822_400, null)).toBe("dsd");
        expect(x("FLAC", 24, 96_000, 2_000)).toBe("hires");
        expect(x("FLAC", 16, 44_100, 900)).toBe("cd");
        expect(x("MP3", null, 44_100, 245)).toBe("high");
        expect(x("MP3", null, 44_100, 128)).toBe("standard");
        expect(x(null, null, null, null)).toBe("unknown");
    });
});
