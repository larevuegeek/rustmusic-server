// Lancer un épisode de podcast ou une radio dans le lecteur (mode « média »).

import { sendJson } from "$lib/api/json";
import { toastFailure } from "$lib/api/notify";
import { outputStore } from "$lib/stores/audio/output.store";
import { serverPanel } from "$lib/stores/ui/panels.store";
import { player } from "$lib/stores/player/player.store";
import { activeProfil } from "$lib/stores/profil/profil.store";
import { get } from "svelte/store";
import type { Episode, RadioStation, SavedRadio } from "$lib/types/response/online";
import { coverUrl } from "$lib/utils/cover";

// L'élément audio n'envoie pas l'en-tête X-Profil-Id : le profil va dans l'adresse
const profil = () => (get(activeProfil) ? `profil=${get(activeProfil)}` : "");


/** Un épisode : reprise à sa position, à la vitesse retenue pour son émission. */
export async function playEpisode(episode: Episode, podcastTitle: string, coverPath: string | null) {
    const { result } = await sendJson<number | null>(`/api/podcasts/episodes/${episode.id}/speed`);
    player.playMedia({
        kind: "episode",
        title: episode.title,
        subtitle: podcastTitle,
        image: coverUrl(coverPath) ?? episode.image_url,
        src: `/api/podcasts/episodes/${episode.id}/audio?${profil()}`,
        episodeId: episode.id,
        start: episode.played ? 0 : episode.position,
        rate: result?.data ?? 1,
        duration: episode.duration ?? 0,
    });
}

/** Une favorite ou une récente, au format de l'annuaire. */
export function asStation(radio: SavedRadio): RadioStation {
    return {
        uuid: radio.uuid,
        name: radio.name,
        stream_url: radio.stream_url,
        homepage: radio.homepage,
        favicon: radio.favicon_url,
        country_code: radio.country_code,
        tags: radio.tags ? radio.tags.split(",").map((t) => t.trim()).filter(Boolean) : [],
        codec: radio.codec,
        bitrate: radio.bitrate,
        reduced_quality: radio.reduced_quality,
        variants: [],
    };
}

const isHls = (url: string, codec: string | null) => /\.m3u8(\?|$)/i.test(url) || /hls/i.test(codec ?? "");

/** Un `<audio>` ne lit pas le HLS partout : une autre version de la station si elle existe, sinon hls.js. */
function forBrowser(station: RadioStation): RadioStation {
    if (!isHls(station.stream_url, station.codec)) return station;
    const plain = station.variants.find((v) => !isHls(v.stream_url, v.codec));
    return plain ? { ...station, stream_url: plain.stream_url, codec: plain.codec, bitrate: plain.bitrate } : station;
}

/** Une station : notée côté serveur, puis lue par son relais. */
export async function playRadio(chosen: RadioStation, radioId: number | null = null, logoPath: string | null = null) {
    const station = forBrowser(chosen);
    // Sortie « carte son du serveur » : le serveur lit lui-même le flux.
    if (get(outputStore).target === "local") {
        const outcome = await sendJson("/api/local/radio", "POST", { station, radio_id: radioId });
        if (!toastFailure(outcome)) return false;
        if (get(player).playing) player.toggle();
        serverPanel.set("local");
        return true;
    }
    const { result, error } = await sendJson("/api/radios/play", "POST", { station, radio_id: radioId });
    if (error || !result?.valid) return false;
    // Sortie « appareil du réseau » : le lecteur UPnP lit le flux, ou le serveur l'envoie en AirPlay.
    if (get(outputStore).target === "network") {
        const outcome = await sendJson("/api/network/radio", "POST", {
            stream_url: station.stream_url, name: station.name, codec: station.codec ?? null, favicon: station.favicon ?? null,
        });
        if (!toastFailure(outcome)) return false;
        if (get(player).playing) player.toggle();
        serverPanel.set("network");
        return true;
    }
    const quality = [station.codec, station.bitrate ? `${station.bitrate} kb/s` : null].filter(Boolean).join(" · ");
    player.playMedia({
        kind: "radio",
        title: station.name,
        subtitle: quality || null,
        image: coverUrl(logoPath) ?? station.favicon,
        src: `/api/radios/stream?url=${encodeURIComponent(station.stream_url)}&${profil()}`,
        hls: isHls(station.stream_url, station.codec),
        // Le lecteur en a besoin : étoile des favorites, précédente / suivante, ligne d'état
        station: chosen,
        radioId,
        logoPath,
    });
    return true;
}
