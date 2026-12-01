// Mise en forme des valeurs pour l'affichage.

import { get } from "svelte/store";

import { lang, t } from "$lib/i18n/i18n";

/** 12345 → « 12 345 » : un nombre dans la langue de l'interface (`maximumFractionDigits` en option). */
export function formatNumber(n: number, maximumFractionDigits?: number): string {
    return n.toLocaleString(get(lang), maximumFractionDigits === undefined ? undefined : { maximumFractionDigits });
}

/** 245.3 → "4:05" ; 3725 → "1:02:05". */
export function formatDuration(seconds: number | null | undefined): string {
    if (!seconds || seconds < 0) {
        return "—";
    }

    const total = Math.round(seconds);
    const h = Math.floor(total / 3600);
    const m = Math.floor((total % 3600) / 60);
    const s = total % 60;
    const ss = String(s).padStart(2, "0");

    return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/** 34_000_000 → "32,4 Mo" (« 32.4 MB » en anglais : unités de la langue de l'interface). */
export function formatSize(bytes: number | null | undefined): string {
    if (!bytes) {
        return "—";
    }

    const tr = get(t);
    const units = ["server.size_b", "server.size_kb", "server.size_mb", "server.size_gb", "server.size_tb"].map((key) => tr(key));
    let value = bytes;
    let unit = 0;

    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit++;
    }

    return `${value.toLocaleString(get(lang), { maximumFractionDigits: 1 })} ${units[unit]}`;
}

/** Qualité courte : "FLAC 24/96", "DSD64", "MP3 320". */
export function formatQuality(format: string | null, bits: number | null, rate: number | null, bitrate?: number | null): string {
    if (!format) {
        return "";
    }

    if ((format === "DSF" || format === "DFF" || format === "SACD") && rate) {
        return `DSD${Math.round(rate / 44100)}`;
    }

    if (bits && rate) {
        return `${format} ${bits}/${Number((rate / 1000).toFixed(1))}`;
    }

    return bitrate ? `${format} ${bitrate}` : format;
}

/** Haute résolution : plus de 16 bits ou plus de 48 kHz, ou DSD. */
export function isHiRes(bits: number | null, rate: number | null, format?: string | null): boolean {
    return format === "DSF" || format === "DFF" || format === "SACD" || (bits ?? 0) > 16 || (rate ?? 0) > 48000;
}
