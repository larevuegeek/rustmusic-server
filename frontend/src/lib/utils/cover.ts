// Adresse d'une pochette du serveur (GET /api/covers), à partir de son chemin
// dans le dossier des pochettes. Une seule construction pour toute l'interface.

export type CoverSize = "thumb" | "full" | "blur";

/** Pochette à la taille voulue (vignette par défaut) ; `null` sans chemin. */
export function coverUrl(path: string | null | undefined, size: CoverSize = "thumb", extra: Record<string, string | number> = {}): string | null {
    if (!path) return null;
    const params = [`path=${encodeURIComponent(path)}`];
    if (size !== "full") params.push(`size=${size}`);
    for (const [key, value] of Object.entries(extra)) params.push(`${key}=${encodeURIComponent(String(value))}`);
    return `/api/covers?${params.join("&")}`;
}
