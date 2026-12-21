// Dates renvoyées par le serveur (UTC, format SQLite « AAAA-MM-JJ HH:MM:SS »)
// affichées à l'heure locale.

/**
 * Une date du serveur : « AAAA-MM-JJ HH:MM:SS » (SQLite, sans fuseau) est en UTC ;
 * une date ISO garde son fuseau. `null` si elle est absente ou illisible.
 */
export function parseServerDate(value: string | null | undefined): Date | null {
    if (!value) return null;
    const sql = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}(:\d{2}(\.\d+)?)?$/.test(value.trim());
    const date = new Date(sql ? `${value.trim().replace(" ", "T")}Z` : value);
    return Number.isNaN(date.getTime()) ? null : date;
}

export function formatDateTime(value: string | null): string {
    if (!value) {
        return "—";
    }

    const date = parseServerDate(value);

    return date ? date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : value;
}

/** Instant (ms) d'une date du serveur, `NaN` si illisible. */
function instant(value: string): number {
    return parseServerDate(value)?.getTime() ?? Number.NaN;
}

/** « il y a 8 min », « hier »… dans la langue de l'interface (repris de la 0.4). */
export function ilYA(value: string | null | undefined, locale: string, style: "long" | "short" = "long"): string {
    if (!value) return "";
    const at = instant(value);
    if (Number.isNaN(at)) return "";
    const seconds = Math.round((at - Date.now()) / 1000);
    const fmt = new Intl.RelativeTimeFormat(locale, { numeric: "auto", style });
    const abs = Math.abs(seconds);
    if (abs < 60) return fmt.format(0, "second");
    if (abs < 3600) return fmt.format(Math.round(seconds / 60), "minute");
    if (abs < 86400) return fmt.format(Math.round(seconds / 3600), "hour");
    if (abs < 86400 * 30) return fmt.format(Math.round(seconds / 86400), "day");
    if (abs < 86400 * 365) return fmt.format(Math.round(seconds / (86400 * 30)), "month");
    return fmt.format(Math.round(seconds / (86400 * 365)), "year");
}

/** « 21 décembre 2026 », « December 21, 2026 », « 21 декабря 2026 г. » : mois au génitif après le jour. */
export function formatLongDate(date: Date, locale: string, timeZone?: string): string {
    return date.toLocaleDateString(locale, { day: "numeric", month: "long", year: "numeric", timeZone });
}

/** « 21 décembre », « 21 декабря ». */
export function formatDayMonth(date: Date, locale: string, timeZone?: string): string {
    return date.toLocaleDateString(locale, { day: "numeric", month: "long", timeZone });
}

/** « décembre 2026 », « декабрь 2026 г. » : mois seul, au nominatif. */
export function formatMonthYear(date: Date, locale: string, timeZone?: string): string {
    return date.toLocaleDateString(locale, { month: "long", year: "numeric", timeZone });
}

/** « 1998-05-12 », « 1998 » → « 1998 » ; rien de plausible → « ». */
export function dateToYear(value: string | number | null | undefined): string {
    const match = String(value ?? "").match(/\b(\d{4})\b/);
    const y = match ? Number(match[1]) : 0;
    return y >= 1000 && y <= 2999 ? String(y) : "";
}

/** « 03:07 » : position et durée du hero, à largeur fixe comme la 0.4. */
export function formatTime(seconds: number): string {
    const s = Math.max(0, seconds);
    return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
}

/** « 25 j 6 h », « 18 h 20 min », « 42 min » : une durée d'écoute, unités de la langue. */
export function listenDuration(seconds: number, t: (key: string) => string): string {
    const min = Math.round(seconds / 60);
    const d = Math.floor(min / 1440), h = Math.floor((min % 1440) / 60), m = min % 60;
    if (d > 0) return `${d} ${t("units.day_short")} ${h} ${t("units.hour_short")}`;
    return h > 0 ? `${h} ${t("units.hour_short")} ${String(m).padStart(2, "0")} ${t("units.min_short")}` : `${m} ${t("units.min_short")}`;
}
