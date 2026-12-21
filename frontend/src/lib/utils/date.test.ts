import { afterEach, describe, expect, it, vi } from "vitest";

import { dateToYear, formatDateTime, formatDayMonth, formatLongDate, formatMonthYear, formatTime, ilYA, listenDuration, parseServerDate } from "$lib/utils/date";

describe("parseServerDate", () => {
    it("lit une date SQLite sans fuseau comme de l'UTC", () => {
        expect(parseServerDate("2026-12-01 10:30:00")?.getTime()).toBe(Date.UTC(2026, 11, 1, 10, 30, 0));
    });

    it("accepte les secondes absentes, les fractions et les espaces autour", () => {
        expect(parseServerDate("2026-12-01 10:30")?.getTime()).toBe(Date.UTC(2026, 11, 1, 10, 30));
        expect(parseServerDate("2026-12-01 10:30:05.250")?.getTime()).toBe(Date.UTC(2026, 11, 1, 10, 30, 5, 250));
        expect(parseServerDate("  2026-12-01 10:30:00  ")?.getTime()).toBe(Date.UTC(2026, 11, 1, 10, 30, 0));
    });

    it("garde le fuseau d'une date ISO", () => {
        expect(parseServerDate("2026-12-01T10:30:00Z")?.getTime()).toBe(Date.UTC(2026, 11, 1, 10, 30));
        expect(parseServerDate("2026-12-01T10:30:00+02:00")?.getTime()).toBe(Date.UTC(2026, 11, 1, 8, 30));
        expect(parseServerDate("2026-12-01T10:30:00.000-05:00")?.getTime()).toBe(Date.UTC(2026, 11, 1, 15, 30));
    });

    it("renvoie null pour une valeur absente ou illisible", () => {
        expect(parseServerDate(null)).toBeNull();
        expect(parseServerDate(undefined)).toBeNull();
        expect(parseServerDate("")).toBeNull();
        expect(parseServerDate("pas une date")).toBeNull();
        expect(parseServerDate("2026-13-45 99:99:99")).toBeNull();
    });
});

describe("formatDateTime", () => {
    it("affiche un tiret sans date", () => {
        expect(formatDateTime(null)).toBe("—");
        expect(formatDateTime("")).toBe("—");
    });

    it("rend une date illisible telle quelle", () => {
        expect(formatDateTime("bientôt")).toBe("bientôt");
    });

    it("formate l'instant UTC à l'heure locale", () => {
        const expected = new Date(Date.UTC(2026, 11, 1, 10, 30)).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
        expect(formatDateTime("2026-12-01 10:30:00")).toBe(expected);
    });
});

describe("ilYA", () => {
    afterEach(() => {
        vi.useRealTimers();
    });

    const now = Date.UTC(2026, 11, 1, 12, 0, 0);
    const rtf = (locale: string, style: "long" | "short" = "long") => new Intl.RelativeTimeFormat(locale, { numeric: "auto", style });

    it("compte depuis une date SQL en UTC (pas en heure locale)", () => {
        vi.useFakeTimers();
        vi.setSystemTime(now);
        expect(ilYA("2026-12-01 11:52:00", "fr")).toBe(rtf("fr").format(-8, "minute"));
        expect(ilYA("2026-12-01 09:00:00", "en", "short")).toBe(rtf("en", "short").format(-3, "hour"));
    });

    it("choisit l'unité selon l'écart", () => {
        vi.useFakeTimers();
        vi.setSystemTime(now);
        expect(ilYA("2026-12-01 11:59:30", "fr")).toBe(rtf("fr").format(0, "second"));
        expect(ilYA("2026-11-30 12:00:00", "fr")).toBe(rtf("fr").format(-1, "day"));
        expect(ilYA("2026-09-01 12:00:00", "fr")).toBe(rtf("fr").format(-3, "month"));
        expect(ilYA("2023-12-01 12:00:00", "fr")).toBe(rtf("fr").format(-3, "year"));
    });

    it("renvoie une chaîne vide sans date lisible", () => {
        expect(ilYA(null, "fr")).toBe("");
        expect(ilYA(undefined, "fr")).toBe("");
        expect(ilYA("n'importe quoi", "fr")).toBe("");
    });
});

describe("dateToYear", () => {
    it("extrait une année plausible", () => {
        expect(dateToYear("1998-05-12")).toBe("1998");
        expect(dateToYear("1998")).toBe("1998");
        expect(dateToYear(2004)).toBe("2004");
        expect(dateToYear("Released 1971, remastered")).toBe("1971");
    });

    it("ignore ce qui n'est pas une année", () => {
        expect(dateToYear(null)).toBe("");
        expect(dateToYear(undefined)).toBe("");
        expect(dateToYear("0999")).toBe("");
        expect(dateToYear("12345")).toBe("");
        expect(dateToYear("inconnue")).toBe("");
    });
});

describe("formatTime", () => {
    it("formate en mm:ss à largeur fixe", () => {
        expect(formatTime(0)).toBe("00:00");
        expect(formatTime(187.9)).toBe("03:07");
        expect(formatTime(3725)).toBe("62:05");
    });

    it("ramène une position négative à zéro", () => {
        expect(formatTime(-5)).toBe("00:00");
    });
});

describe("listenDuration", () => {
    const t = (key: string) => `[${key}]`;

    it("minutes seules sous une heure", () => {
        expect(listenDuration(42 * 60, t)).toBe("42 [units.min_short]");
    });

    it("heures et minutes sur deux chiffres", () => {
        expect(listenDuration((18 * 60 + 5) * 60, t)).toBe("18 [units.hour_short] 05 [units.min_short]");
    });

    it("jours et heures au-delà d'un jour", () => {
        expect(listenDuration((25 * 1440 + 6 * 60 + 30) * 60, t)).toBe("25 [units.day_short] 6 [units.hour_short]");
    });
});

describe("dates en toutes lettres", () => {
    const day = new Date(Date.UTC(2026, 11, 21, 12));
    const may = new Date(Date.UTC(2026, 4, 1, 12));

    it("russe : génitif après le jour, nominatif seul", () => {
        expect(formatLongDate(day, "ru", "UTC")).toBe("21 декабря 2026 г.");
        expect(formatDayMonth(day, "ru", "UTC")).toBe("21 декабря");
        expect(formatMonthYear(day, "ru", "UTC")).toBe("декабрь 2026 г.");
        expect(formatMonthYear(may, "ru", "UTC")).toBe("май 2026 г.");
    });

    it("les autres langues restent comme avant", () => {
        expect(formatLongDate(day, "fr", "UTC")).toBe("21 décembre 2026");
        expect(formatLongDate(day, "en", "UTC")).toBe("December 21, 2026");
        expect(formatLongDate(day, "es", "UTC")).toBe("21 de diciembre de 2026");
        expect(formatLongDate(day, "de", "UTC")).toBe("21. Dezember 2026");
        expect(formatLongDate(day, "it", "UTC")).toBe("21 dicembre 2026");
        expect(formatDayMonth(day, "fr", "UTC")).toBe("21 décembre");
        expect(formatDayMonth(day, "en", "UTC")).toBe("December 21");
        expect(formatMonthYear(day, "fr", "UTC")).toBe("décembre 2026");
        expect(formatMonthYear(day, "en", "UTC")).toBe("December 2026");
        expect(formatMonthYear(day, "de", "UTC")).toBe("Dezember 2026");
    });

    it("mêmes textes que l'appel direct d'avant", () => {
        for (const locale of ["fr", "en", "es", "de", "it"]) {
            expect(formatLongDate(day, locale)).toBe(day.toLocaleDateString(locale, { day: "numeric", month: "long", year: "numeric" }));
            expect(formatDayMonth(day, locale)).toBe(day.toLocaleDateString(locale, { day: "numeric", month: "long" }));
            expect(formatMonthYear(day, locale, "UTC")).toBe(day.toLocaleDateString(locale, { month: "long", year: "numeric", timeZone: "UTC" }));
        }
    });
});
