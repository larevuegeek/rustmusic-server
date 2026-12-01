// Types des réponses de /api/podcasts, /api/radios, /api/scrobble — miroirs
// des entités podcast et radio (backend/src/entity) et des annuaires.

export type DirectoryPodcast = {
    title: string;
    author: string | null;
    feed_url: string;
    image_url: string | null;
    genre: string | null;
    episode_count: number | null;
    released_at: string | null;
    /** Annuaire d'origine (« apple »…). */
    source?: string;
};

// Aperçu d'un flux avant l'abonnement (POST /api/podcasts/preview).
export type PodcastPreview = {
    title: string;
    author: string | null;
    description: string | null;
    image_url: string | null;
    link: string | null;
    episode_count: number;
    episodes: { title: string; summary: string | null; published_at: string | null; duration: number | null }[];
};

// Un épisode téléchargé (GET /api/podcasts/downloads) ; `size` en octets.
export type DownloadView = {
    id: number;
    podcast_id: number;
    podcast_title: string;
    cover_path: string | null;
    title: string;
    published_at: string | null;
    duration: number | null;
    file_path: string;
    position: number;
    played: boolean;
    size: number;
};

export type Podcast = {
    id: number;
    feed_url: string;
    title: string;
    author: string | null;
    description: string | null;
    image_url: string | null;
    cover_path: string | null;
    link: string | null;
    checked_at: string | null;
    auto_download: boolean;
    pinned: boolean;
    episode_count: number;
    unplayed_count: number;
    new_count: number;
    latest_at: string | null;
    created_at: string;
};

export type Episode = {
    id: number;
    podcast_id: number;
    title: string;
    summary: string | null;
    description: string | null;
    published_at: string | null;
    duration: number | null;
    audio_url: string;
    audio_type?: string | null;
    audio_size?: number | null;
    image_url: string | null;
    season?: number | null;
    episode?: number | null;
    file_path: string | null;
    position: number;
    played: boolean;
    is_new: boolean;
    path: string;
};

// « À écouter » : l'épisode à plat (serde flatten côté serveur), plus son émission.
export type LatestEpisode = Episode & { podcast_title: string; cover_path: string | null; new_count: number };

// Une version du flux d'une station.
export type StreamVariant = { stream_url: string; codec: string | null; bitrate: number | null; reduced_quality: boolean };

export type Chapter = { start: number; title: string; url?: string };

export type RadioStation = {
    uuid: string | null;
    name: string;
    stream_url: string;
    homepage: string | null;
    favicon: string | null;
    country_code: string | null;
    tags: string[];
    codec: string | null;
    bitrate: number | null;
    reduced_quality: boolean;
    variants: StreamVariant[];
};

// Favorite ou récente : `tags` en texte (séparé par des virgules), logo en cache.
export type SavedRadio = {
    id: number;
    uuid: string | null;
    name: string;
    stream_url: string;
    homepage: string | null;
    favicon_url: string | null;
    logo_path: string | null;
    country_code: string | null;
    tags: string;
    codec: string | null;
    bitrate: number | null;
    reduced_quality: boolean;
};

export type RadioTitle = { id: number; station: string; stream_url: string; title: string; played_at: string; logo_path: string | null };

export type ScrobbleStatus = { user_name: string; now_playing: boolean; pending: number; own_key: boolean };

export type ScrobbleState = { listenbrainz: ScrobbleStatus | null; lastfm: ScrobbleStatus | null; lastfm_builtin_key: boolean };
