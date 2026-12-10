// Tags devinés depuis le chemin d'un fichier : son nom donne le numéro et le titre
// (parfois l'artiste), son dossier l'album et l'année, le dossier au-dessus l'artiste.
// « S:\Musique\Midnight Oil\1997 - 20.000 Watt R.S.L\04 - White Skin Black Heart.mp3 »
// → artiste Midnight Oil, album 20.000 Watt R.S.L, année 1997, piste 4, titre White Skin Black Heart.
// Ce ne sont que des suggestions : rien n'est écrit sans être relu.

export type PathGuess = Partial<Record<"title" | "artist" | "album" | "album_artist" | "year" | "track_number" | "disc_number", string>>;

const DISC_DIR = /^(?:cd|disc|disk|disque|disco)\s*[-_.]?\s*(\d{1,2})$/i;
const YEAR = "((?:19|20)\\d{2})";

const tidy = (s: string) => s.replace(/_/g, " ").replace(/\s+/g, " ").trim();
const number = (s: string) => String(Number(s));
const same = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base" }) === 0;

/** Les dossiers du chemin sous la racine de la bibliothèque (sans le lecteur). */
function folders(path: string, roots: string[]): string[] {
    const norm = path.replace(/\\/g, "/");
    const root = roots
        .map((r) => r.replace(/\\/g, "/").replace(/\/+$/, ""))
        .filter((r) => r && norm.toLowerCase().startsWith(`${r.toLowerCase()}/`))
        .sort((a, b) => b.length - a.length)[0];
    const rest = root ? norm.slice(root.length + 1) : norm;
    const parts = rest.split("/").filter(Boolean);
    parts.pop();
    // Sans racine connue, le lecteur (« S: ») et la racine Unix ne sont pas des dossiers de musique.
    return root ? parts : parts.filter((p, i) => !(i === 0 && /^[a-z]:$/i.test(p)));
}

/** Le dossier de l'album : « 1997 - Album », « Album (1997) », « Artiste - 1997 - Album », « Artiste - Album ». */
function albumFolder(name: string): { artist?: string; album: string; year?: string } {
    const n = tidy(name);
    let m = n.match(new RegExp(`^(.+?)\\s+-\\s+[\\[(]?${YEAR}[\\])]?\\s+-\\s+(.+)$`));
    if (m) return { artist: m[1], year: m[2], album: m[3] };
    m = n.match(new RegExp(`^[\\[(]?${YEAR}[\\])]?\\s*(?:-|\\.|–)?\\s+(.+)$`));
    if (m) return { year: m[1], album: m[2] };
    m = n.match(new RegExp(`^(.+?)\\s*[\\[(]${YEAR}[\\])]$`));
    if (m) {
        const inner = m[1].match(/^(.+?)\s+-\s+(.+)$/);
        return inner ? { artist: inner[1], album: inner[2], year: m[2] } : { album: m[1], year: m[2] };
    }
    m = n.match(/^(.+?)\s+-\s+(.+)$/);
    if (m) return { artist: m[1], album: m[2] };
    return { album: n };
}

export function guessTagsFromPath(path: string, roots: string[] = []): PathGuess {
    const guess: PathGuess = {};
    const file = path.split(/[\\/]/).pop() ?? "";
    let stem = tidy(file.replace(/\.[^.]+$/, ""));

    // ─── Dossiers : disque, album (et année), artiste ───
    const dirs = folders(path, roots);
    let i = dirs.length - 1;
    const disc = i >= 0 ? tidy(dirs[i]).match(DISC_DIR) : null;
    if (disc) {
        guess.disc_number = number(disc[1]);
        i--;
    }
    if (i >= 0) {
        const a = albumFolder(dirs[i]);
        guess.album = a.album;
        if (a.year) guess.year = a.year;
        if (a.artist) guess.artist = a.artist;
        // Le dossier au-dessus de l'album porte l'artiste, s'il n'est pas déjà nommé.
        if (!guess.artist && i >= 1) guess.artist = tidy(dirs[i - 1]);
    }
    if (guess.artist) guess.album_artist = guess.artist;

    // ─── Nom du fichier : « 1-04 Titre », « 04 - Titre », « 04. Artiste - Titre » ───
    let m = stem.match(/^(\d{1,2})[-.](\d{1,3})\s*(?:[-._)]\s*|\s+)(.+)$/);
    if (m) {
        guess.disc_number ??= number(m[1]);
        guess.track_number = number(m[2]);
        stem = m[3];
    } else if ((m = stem.match(/^(\d{1,3})\s*(?:[-._)]\s*|\s+)(.+)$/))) {
        guess.track_number = number(m[1]);
        stem = m[2];
    }
    stem = stem.replace(/^[-.\s]+/, "").trim();

    const parts = stem.split(/\s+-\s+/).map((p) => p.trim()).filter(Boolean);
    if (parts.length >= 2) {
        // « Artiste - Titre » ; « Artiste - Album - Titre » ; l'album ou l'artiste déjà connus s'effacent.
        const rest = parts.filter((p) => !(guess.album && same(p, guess.album)));
        const head = rest.length >= 2 ? rest[0] : null;
        if (head && guess.artist && same(head, guess.artist)) rest.shift();
        else if (head) {
            guess.artist = head;
            rest.shift();
        }
        stem = rest.join(" - ");
    }
    if (stem) guess.title = stem;
    return guess;
}

/** Les champs qu'une suggestion peut remplir dans l'éditeur. */
export const GUESS_FIELDS = ["title", "artist", "album", "album_artist", "year", "track_number", "disc_number"] as const;
