// Types des réponses de /api/tags/* — miroirs de commands/tags (backend).

export type EditableTags = {
    title: string | null;
    artist: string | null;
    album: string | null;
    album_artist: string | null;
    year: string | null;
    genre: string | null;
    comment: string | null;
    composer: string | null;
    track_number: number | null;
    total_tracks: number | null;
    disc_number: number | null;
    total_discs: number | null;
};

export type TagField = keyof EditableTags;

export type EmbeddedImage = {
    id: string;
    index: number;
    kind: string;
    picture_type: number;
    is_cover: boolean;
    mime_type: string;
    description: string | null;
    bytes: number;
    src: string;
};

// Image envoyée ou téléchargée : `path` est le jeton à renvoyer à l'écriture.
export type StagedImage = {
    path: string;
    src: string;
    mime_type: string;
    width: number;
    height: number;
    bytes: number;
};

export type WorkshopTrack = {
    path: string;
    tags: EditableTags;
    cover: string | null;
    readable: boolean;
    writable: boolean;
};

// Charge utile d'écriture : absent = inchangé, chaîne vide = effacé.
export type ImageSlotPayload = { id?: string; path?: string; picture_type: number; description?: string };
export type TagEditPayload = Partial<Record<TagField, string>> & { images?: ImageSlotPayload[]; cover?: ImageSlotPayload };

export type BatchProgress = { job_id: string; done: number; total: number; failed: number; current: string };
export type BatchReport = { job_id: string; total: number; succeeded: number; failures: { path: string; error: string }[]; cancelled: boolean };
export type BatchState = { progress: BatchProgress | null; done: BatchReport | null };

export type MoveView = {
    from: string;
    from_name: string;
    to: string;
    to_name: string;
    unchanged: boolean;
    blocked: boolean;
    issues: string[];
    missing: string[];
};

export type RenamePreview = { moves: MoveView[]; ready: number; blocked: number; unchanged: number };
export type MoveOutcome = { batch_id: string; succeeded: number; failed: { path: string; message: string }[] };

export type JournalEntry = {
    id: string;
    kind: "rename" | "restructure" | "tags" | string;
    pattern: string | null;
    created_at: string;
    total: number;
    succeeded: number;
    failed: number;
    undone_at: string | null;
};

export type LyricsWord = { text: string; start_ms: number; end_ms: number | null };

/** Ligne d'un Lyricsfile ; `words` absent quand elle n'est synchronisée qu'à la ligne. */
export type LyricsWordLine = { text: string; start_ms: number; end_ms: number | null; words?: LyricsWord[] };

export type Lyrics = {
    track_id: string;
    plain: string | null;
    synced: string | null;
    source: string;
    fetched_at: number;
    /** Paroles mot à mot (Lyricsfile), quand il y en a. */
    word_lines?: LyricsWordLine[];
    /** Fichiers posés à côté du morceau d'où sortent les lignes et les mots, par leur extension. */
    lines_file?: string;
    words_file?: string;
    /** Mots venus de LRCLIB, lignes du fichier (#70). */
    words_online?: boolean;
    /** Paroles du fichier sans mots, LRCLIB pas encore consulté : demander `POST /api/tags/lyrics/words`. */
    words_lookup?: boolean;
};

export type MetadataSource = "deezer" | "musicbrainz";

export type AlbumHit = { id: string; title: string; artist: string; cover: string | null; track_count: number; detail: string | null };

export type AlbumTrack = { key: number; position: number; disc: number; title: string; artist: string; duration: number; composer: string | null; id: string };

export type AlbumDetail = { id: string; title: string; artist: string; year: string | null; genre: string | null; cover: string | null; tracks: AlbumTrack[] };

export type TrackMatch = { local_index: number; remote_key: number | null; score: number; confidence: "sure" | "doubtful" | "rejected" };

export type MatchProposal = { album: AlbumDetail; matches: TrackMatch[] };
