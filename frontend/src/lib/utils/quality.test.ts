import { describe, expect, it } from "vitest";

import type { AlbumListRow } from "$lib/types/response/library";
import { albumFormats, albumMixed, albumQualities, albumTiers, dsdLabel, hasSound, khz, mosaicCovers, nominalBitrate, qualityLevels, soundsOf, tracksOf, trackQuality } from "$lib/utils/quality";

const SANS = "Sans format";

/** Un album tel que le serveur le décrit : « rang|format|bits|fréquence|débit|titres ». */
function album(id: string, qualities: string, q: Partial<AlbumListRow> = {}): AlbumListRow {
    return {
        id, library_id: 1, title: id, album_type: "album", artist_id: `art-${id}`, artist: `Artiste ${id}`, year: null, genre: null,
        cover_url: null, total_tracks: 10, total_duration: 2400, participation: false, max_bits: null, max_sample_rate: null,
        created_at: "", qualities, ...q,
    };
}

const levels = (raw: string) => albumQualities(album("a", raw)).map((q) => [q.tier, q.group, q.tracks]);

describe("onglet Qualité : ce que contient un album", () => {
    it("un seul niveau", () => {
        expect(levels("5|FLAC|24|96000|2850|12")).toEqual([["hires", "24/96", 12]]);
        expect(levels("6|DSF|1|5644800|0|9")).toEqual([["dsd", "DSD128", 9]]);
        expect(levels("3|MP3|0|44100|245|10")).toEqual([["high", "MP3 256", 10]]);
    });

    it("24 bits et CD : présent aux deux niveaux, avec ses titres de chacun", () => {
        const a = album("in-utero", "4|FLAC|16|44100|882|12;5|FLAC|24|96000|3053|12");
        expect(albumTiers(a)).toEqual(["hires", "cd"]);
        expect(albumMixed(a)).toBe(true);
        expect(tracksOf([a], { tier: "hires", group: null }, SANS)).toBe(12);
        expect(soundsOf([a], { tier: "hires", group: "24/96" }, SANS)).toEqual(["5|FLAC|24|96000"]);
    });

    it("un format avec perte n'a qu'un débit : la moyenne de ses titres", () => {
        expect(levels("3|MP3|0|44100|320|1;3|MP3|0|48000|240|3")).toEqual([["high", "MP3 256", 4]]);
        expect(soundsOf([album("a", "3|MP3|0|44100|320|1;3|MP3|0|48000|240|3")], { tier: "high", group: null }, SANS)).toEqual(["3|MP3"]);
    });

    it("un titre illisible ne range pas l'album parmi les inconnus", () => {
        expect(levels("4|FLAC|16|44100|900|9;0||0|0|0|1")).toEqual([["cd", "FLAC", 9]]);
        expect(levels("0|AAC|0|44100|0|1")).toEqual([["unknown", "AAC", 1]]);
        expect(albumTiers(album("vide", ""))).toEqual(["unknown"]);
    });

    it("niveau et format se vérifient sur les mêmes titres", () => {
        const a = album("a", "5|FLAC|24|96000|2850|10;3|MP3|0|44100|320|2");
        expect(albumFormats(a)).toEqual(["FLAC", "MP3"]);
        expect([hasSound(a, ["hires"]), hasSound(a, [], ["MP3"]), hasSound(a, ["hires"], ["MP3"]), hasSound(a, ["cd"])]).toEqual([true, true, false, false]);
    });
});

describe("onglet Qualité : libellés", () => {
    it("fréquences, DSD et débits nominaux", () => {
        expect([khz(96_000), khz(44_100), khz(176_400)]).toEqual(["96", "44.1", "176.4"]);
        expect([dsdLabel(2_822_400), dsdLabel(6_144_000), dsdLabel(1_000_000)]).toEqual(["DSD64", "DSD128 (48k base)", "DSD"]);
        expect([nominalBitrate(245), nominalBitrate(320), nominalBitrate(100), nominalBitrate(0)]).toEqual([256, 320, 96, 64]);
        expect([nominalBitrate(755, "DTS"), nominalBitrate(1509, "DTS"), nominalBitrate(448, "AC3")]).toEqual([768, 1536, 448]);
    });
});

describe("onglet Qualité : niveaux, groupes, mosaïque", () => {
    const albums = [
        album("h1", "5|FLAC|24|44100|1600|10"),
        album("h2", "5|FLAC|24|96000|2900|10"),
        album("h3", "5|FLAC|24|96000|2900|12;2|MP3|0|44100|128|12"),
        album("u1", "0|AAC|0|0|0|3"),
        album("u2", "0||0|0|0|1"),
    ];

    it("niveaux du meilleur au moins bon, groupes par rang puis par nombre", () => {
        const niveaux = qualityLevels(albums, SANS);
        expect(niveaux.map((n) => [n.tier.key, n.albums.map((a) => a.id)])).toEqual([["hires", ["h1", "h2", "h3"]], ["standard", ["h3"]], ["unknown", ["u1", "u2"]]]);
        expect(niveaux[0].groups.map((g) => [g.label, g.albums.length])).toEqual([["24/96", 2], ["24/44.1", 1]]);
        expect(niveaux[0].mixed).toBe(1);
        expect(niveaux[2].groups.map((g) => g.label)).toEqual(["AAC", SANS]);
        expect(tracksOf(albums, { tier: "hires", group: "24/96" }, SANS)).toBe(22);
        expect(soundsOf(albums, { tier: "unknown", group: SANS }, SANS)).toEqual(["0||0|0"]);
    });

    it("mosaïque : artistes différents d'abord, puis les albums les plus longs", () => {
        const liste = [
            album("m1", "", { cover_url: "c1", artist_id: "x", total_duration: 100 }),
            album("m2", "", { cover_url: "c2", artist_id: "x", total_duration: 900 }),
            album("m3", "", { cover_url: "c3", artist_id: "y", total_duration: 50 }),
            album("m4", "", { cover_url: null, artist_id: "z", total_duration: 999 }),
        ];
        expect(mosaicCovers(liste)).toEqual(["c2", "c3", "c1"]);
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
