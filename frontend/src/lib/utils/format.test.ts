import { get } from "svelte/store";
import { describe, expect, it } from "vitest";

import { lang } from "$lib/i18n/i18n";
import { formatDuration, formatNumber, formatQuality, formatSize, isHiRes } from "$lib/utils/format";

// Hors navigateur, la langue de l'interface est le français. Les séparateurs de
// milliers français sont des espaces insécables : ramenés à des espaces simples.
const spaces = (s: string) => s.replace(/\s/g, " ");

describe("formatNumber", () => {
    it("utilise la langue de l'interface", () => {
        expect(get(lang)).toBe("fr");
        expect(spaces(formatNumber(12345))).toBe("12 345");
        expect(formatNumber(12345)).toBe((12345).toLocaleString("fr"));
    });

    it("limite les décimales sur demande", () => {
        expect(formatNumber(3.14159, 2)).toBe("3,14");
        expect(formatNumber(2.5, 0)).toBe((2.5).toLocaleString("fr", { maximumFractionDigits: 0 }));
    });
});

describe("formatDuration", () => {
    it("m:ss sous une heure", () => {
        expect(formatDuration(245.3)).toBe("4:05");
        expect(formatDuration(59.6)).toBe("1:00");
        expect(formatDuration(7)).toBe("0:07");
    });

    it("h:mm:ss au-delà", () => {
        expect(formatDuration(3725)).toBe("1:02:05");
        expect(formatDuration(36000)).toBe("10:00:00");
    });

    it("un tiret sans durée valable", () => {
        expect(formatDuration(0)).toBe("—");
        expect(formatDuration(-3)).toBe("—");
        expect(formatDuration(null)).toBe("—");
        expect(formatDuration(undefined)).toBe("—");
    });
});

describe("formatSize", () => {
    it("un tiret sans taille", () => {
        expect(formatSize(0)).toBe("—");
        expect(formatSize(null)).toBe("—");
        expect(formatSize(undefined)).toBe("—");
    });

    it("choisit l'unité binaire et les libellés français", () => {
        expect(formatSize(512)).toBe("512 o");
        expect(formatSize(1536)).toBe("1,5 Ko");
        expect(formatSize(34_000_000)).toBe("32,4 Mo");
        expect(formatSize(5 * 1024 ** 3)).toBe("5 Go");
    });

    it("s'arrête au téraoctet", () => {
        expect(spaces(formatSize(2 * 1024 ** 5))).toBe("2 048 To");
    });
});

describe("formatQuality", () => {
    it("rien sans format", () => {
        expect(formatQuality(null, 24, 96000)).toBe("");
    });

    it("DSD d'après la fréquence", () => {
        expect(formatQuality("DSF", 1, 2_822_400)).toBe("DSD64");
        expect(formatQuality("DFF", 1, 5_644_800)).toBe("DSD128");
    });

    it("bits/kHz pour le PCM", () => {
        expect(formatQuality("FLAC", 24, 96000)).toBe("FLAC 24/96");
        expect(formatQuality("FLAC", 16, 44100)).toBe("FLAC 16/44.1");
    });

    it("débit, sinon le format seul", () => {
        expect(formatQuality("MP3", null, 44100, 320)).toBe("MP3 320");
        expect(formatQuality("MP3", null, null)).toBe("MP3");
    });
});

describe("isHiRes", () => {
    it("qualité CD et 48 kHz ne sont pas de la haute résolution", () => {
        expect(isHiRes(16, 44100)).toBe(false);
        expect(isHiRes(16, 48000)).toBe(false);
        expect(isHiRes(null, null)).toBe(false);
    });

    it("plus de 16 bits, plus de 48 kHz ou DSD", () => {
        expect(isHiRes(24, 44100)).toBe(true);
        expect(isHiRes(16, 96000)).toBe(true);
        expect(isHiRes(null, null, "DSF")).toBe(true);
        expect(isHiRes(null, null, "SACD")).toBe(true);
    });
});
