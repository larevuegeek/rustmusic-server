// Adresse du flux d'un morceau et qualité voulue (économie de données).

import { settingsStore } from "$lib/stores/settings/settings.store";

/** Débit AAC du flux selon le réglage du profil (kbit/s), 0 pour le fichier d'origine. */
export function lossyBitrate(): number {
    const quality = settingsStore.get("stream_quality");
    const fixed: Record<string, number> = { aac_256: 256, aac_160: 160, aac_96: 96 };
    if (quality in fixed) return fixed[quality];
    return quality === "auto" && meteredConnection() ? 160 : 0;
}

/** Réseau mobile, ou économie de données demandée au navigateur (API Network
 *  Information, Chrome et Android ; ailleurs, réputé illimité). */
function meteredConnection(): boolean {
    const connection = (navigator as Navigator & {
        connection?: { saveData?: boolean; type?: string; effectiveType?: string };
    }).connection;
    if (!connection) return false;
    return !!connection.saveData || connection.type === "cellular" || ["slow-2g", "2g", "3g"].includes(connection.effectiveType ?? "");
}

/** Adresse du flux d'un morceau, à la qualité voulue, éventuellement depuis `start` secondes. */
export function streamUrl(trackId: string, start?: number): string {
    const kbps = lossyBitrate();
    const params = [kbps ? `format=aac&bitrate=${kbps}` : "", start !== undefined ? `start=${start.toFixed(2)}` : ""].filter(Boolean);
    return `/api/stream/${encodeURIComponent(trackId)}${params.length ? `?${params.join("&")}` : ""}`;
}
