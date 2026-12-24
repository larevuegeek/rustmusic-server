// Lancer un épisode de podcast ou une radio dans le lecteur (mode « média »).

import { sendJson } from "$lib/api/json";
import { toastFailure } from "$lib/api/notify";
import { outputStore } from "$lib/stores/audio/output.store";
import { serverPanel } from "$lib/stores/ui/panels.store";
import { player, type Media } from "$lib/stores/player/player.store";
import { activeProfil } from "$lib/stores/profil/profil.store";
import { settingsStore } from "$lib/stores/settings/settings.store";
import { get } from "svelte/store";
import type { Episode, LatestEpisode, RadioStation, SavedRadio } from "$lib/types/response/online";
import { coverUrl } from "$lib/utils/cover";

// L'élément audio n'envoie pas l'en-tête X-Profil-Id : le profil va dans l'adresse
const profil = () => (get(activeProfil) ? `profil=${get(activeProfil)}` : "");


const episodeMedia = (episode: Episode, podcastTitle: string, coverPath: string | null, rate: number): Media => ({
    kind: "episode",
    title: episode.title,
    subtitle: podcastTitle,
    image: coverUrl(coverPath) ?? episode.image_url,
    src: `/api/podcasts/episodes/${episode.id}/audio?${profil()}`,
    episodeId: episode.id,
    start: episode.played ? 0 : episode.position,
    rate,
    duration: episode.duration ?? 0,
});

/** Un épisode : reprise à sa position, à la vitesse retenue pour son émission. */
export async function playEpisode(episode: Episode, podcastTitle: string, coverPath: string | null) {
    const { result } = await sendJson<number | null>(`/api/podcasts/episodes/${episode.id}/speed`);
    player.playMedia(episodeMedia(episode, podcastTitle, coverPath, result?.data ?? 1));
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

/** La station lue par le relais du serveur. `chosen` : celle que montre le lecteur. */
function radioMedia(station: RadioStation, chosen: RadioStation, radioId: number | null, logoPath: string | null): Media {
    const quality = [station.codec, station.bitrate ? `${station.bitrate} kb/s` : null].filter(Boolean).join(" · ");
    return {
        kind: "radio",
        title: station.name,
        subtitle: quality || null,
        image: coverUrl(logoPath) ?? station.favicon,
        src: `/api/radios/stream?url=${encodeURIComponent(station.stream_url)}&${profil()}`,
        streamUrl: station.stream_url,
        hls: isHls(station.stream_url, station.codec),
        // Le lecteur en a besoin : étoile des favorites, précédente / suivante, ligne d'état
        station: chosen,
        radioId,
        logoPath,
    };
}

type Left =
    | { kind: "radio"; radio: SavedRadio; radio_id: number | null }
    | { kind: "episode"; episode: LatestEpisode; speed: number };

/** À l'ouverture : la radio ou l'épisode laissé dans le lecteur, en pause (réglage « Reprendre là où je m'étais arrêté »). */
export async function restoreMedia() {
    if (settingsStore.get("resume_playback") === "false") return;
    const { result } = await sendJson<Left | null>("/api/playback/media");
    const left = result?.data;
    // Fonction coupée dans ce profil depuis : la file garde sa place
    if (!left || settingsStore.get(left.kind === "radio" ? "radios" : "podcasts") !== "true") return;
    if (left.kind === "episode") {
        const media = episodeMedia(left.episode, left.episode.podcast_title, left.episode.cover_path, left.speed);
        // Position et vitesse du lecteur : elles ont pu être changées avant de lancer
        player.restoreMedia({ ...media, resume: () => player.playMedia({ ...(get(player).media ?? media), resume: undefined }) });
        return;
    }
    const station = asStation(left.radio);
    const media = radioMedia(station, station, left.radio_id, left.radio.logo_path);
    player.restoreMedia({
        ...media,
        resume: async () => {
            await sendJson("/api/radios/play", "POST", { station, radio_id: left.radio_id });
            player.playMedia(media);
        },
    });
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
    player.playMedia(radioMedia(station, chosen, radioId, logoPath));
    return true;
}
