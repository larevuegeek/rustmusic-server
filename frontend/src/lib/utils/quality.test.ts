import { describe, expect, it } from "vitest";

import type { AlbumListRow } from "$lib/types/response/library";
import { albumGroup, albumMixed, albumTier, dsdLabel, khz, matchesPick, mosaicCovers, nominalBitrate, qualityLevels } from "$lib/utils/quality";

const SANS = "Sans format";

/** Un album tel que le serveur le décrit (agrégats de qualité compris). */
function album(id: string, q: Partial<AlbumListRow>): AlbumListRow {
    return {
        id, library_id: 1, title: id, album_type: "album", artist_id: `art-${id}`, artist: `Artiste ${id}`, year: null, genre: null,
        cover_url: null, total_tracks: 10, total_duration: 2400, participation: false, max_bits: null, max_sample_rate: null,
        created_at: "", quality_min: null, quality_max: null, min_bits: null, min_sample_rate: null, lossy_bitrate: null, formats: null,
        ...q,
    };
}

const tierGroup = (a: AlbumListRow) => {
    const tier = albumTier(a);
    return [tier.key, albumGroup(a, tier, SANS).label];
};

describe("onglet Qualité : les cas du cahier des charges", () => {
    it("24/96 entièrement en FLAC : Hi-Res, 24/96", () => {
        expect(tierGroup(album("a", { quality_min: 5, quality_max: 5, min_bits: 24, min_sample_rate: 96_000, formats: "FLAC" }))).toEqual(["hires", "24/96"]);
    });

    it("FLAC 16 bits avec un bonus MP3 320 : Haute qualité, mixte, MP3 320", () => {
        const a = album("b", { quality_min: 3, quality_max: 4, min_bits: 16, min_sample_rate: 44_100, lossy_bitrate: 320, formats: "FLAC,MP3" });
        expect(tierGroup(a)).toEqual(["high", "MP3 320"]);
        expect(albumMixed(a)).toBe(true);
    });

    it("DSF à 5 644 800 Hz : DSD, DSD128", () => {
        expect(tierGroup(album("c", { quality_min: 6, quality_max: 6, min_bits: 1, min_sample_rate: 5_644_800, formats: "DSF" }))).toEqual(["dsd", "DSD128"]);
    });

    it("MP3 à débit variable de 245 kbit/s : Haute qualité, MP3 256", () => {
        expect(tierGroup(album("d", { quality_min: 3, quality_max: 3, lossy_bitrate: 245, formats: "MP3" }))).toEqual(["high", "MP3 256"]);
    });

    it("un seul AAC sans débit : Inconnue, AAC", () => {
        expect(tierGroup(album("e", { formats: "AAC" }))).toEqual(["unknown", "AAC"]);
        expect(tierGroup(album("e2", {}))).toEqual(["unknown", SANS]);
    });

    it("FLAC 16 bits avec un morceau sans info : Qualité CD, FLAC", () => {
        const a = album("f", { quality_min: 4, quality_max: 4, min_bits: 16, min_sample_rate: 44_100, formats: "FLAC" });
        expect(tierGroup(a)).toEqual(["cd", "FLAC"]);
        expect(albumMixed(a)).toBe(false);
    });
});

describe("onglet Qualité : libellés", () => {
    it("fréquences, DSD et débits nominaux", () => {
        expect([khz(96_000), khz(44_100), khz(176_400)]).toEqual(["96", "44.1", "176.4"]);
        expect([dsdLabel(2_822_400), dsdLabel(6_144_000), dsdLabel(1_000_000)]).toEqual(["DSD64", "DSD128 (48k base)", "DSD"]);
        expect([nominalBitrate(245), nominalBitrate(320), nominalBitrate(100), nominalBitrate(0)]).toEqual([256, 320, 96, 64]);
        // Format avec perte par défaut : MP3 ; sans perte par défaut : FLAC.
        expect(albumGroup(album("g", { lossy_bitrate: 128 }), albumTier(album("g", { quality_min: 2 })), SANS).label).toBe("MP3 128");
        expect(albumGroup(album("h", {}), albumTier(album("h", { quality_min: 4 })), SANS).label).toBe("FLAC");
    });
});

describe("onglet Qualité : niveaux, groupes, mosaïque", () => {
    const albums = [
        album("h1", { quality_min: 5, quality_max: 5, min_bits: 24, min_sample_rate: 44_100, formats: "FLAC" }),
        album("h2", { quality_min: 5, quality_max: 5, min_bits: 24, min_sample_rate: 96_000, formats: "FLAC" }),
        album("h3", { quality_min: 5, quality_max: 5, min_bits: 24, min_sample_rate: 96_000, formats: "FLAC" }),
        album("s1", { quality_min: 2, quality_max: 4, lossy_bitrate: 128, formats: "MP3,FLAC" }),
        album("u1", { formats: "AAC" }),
    ];

    it("niveaux du meilleur au moins bon, groupes par rang puis par nombre", () => {
        const niveaux = qualityLevels(albums, SANS);
        expect(niveaux.map((n) => n.tier.key)).toEqual(["hires", "standard", "unknown"]);
        expect(niveaux[0].groups.map((g) => [g.label, g.albums.length])).toEqual([["24/96", 2], ["24/44.1", 1]]);
        expect(niveaux[1].mixed).toBe(1);
    });

    it("filtre sur un niveau, ou sur un de ses groupes", () => {
        expect(albums.filter((a) => matchesPick(a, { tier: "hires", group: "24/96" }, SANS)).map((a) => a.id)).toEqual(["h2", "h3"]);
        expect(albums.filter((a) => matchesPick(a, { tier: "hires", group: null }, SANS))).toHaveLength(3);
    });

    it("mosaïque : artistes différents d'abord, puis les albums les plus longs", () => {
        const liste = [
            album("m1", { cover_url: "c1", artist_id: "x", total_duration: 100 }),
            album("m2", { cover_url: "c2", artist_id: "x", total_duration: 900 }),
            album("m3", { cover_url: "c3", artist_id: "y", total_duration: 50 }),
            album("m4", { cover_url: null, artist_id: "z", total_duration: 999 }),
        ];
        expect(mosaicCovers(liste)).toEqual(["c2", "c3", "c1"]);
    });
});
