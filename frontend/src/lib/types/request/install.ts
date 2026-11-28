// Types des échanges avec /api/install/* — miroirs de
// backend/src/request/install/
export type AdminData = {
    server_name: string;
    username: string;
    email: string;
    password: string;
};

export type LibraryData = {
    profil_name: string;
    library_name: string;
    paths: string[];
};

// Nature d'une entrée de l'explorateur — pilote l'icône affichée.
export type BrowseEntryKind = "dir" | "fixed" | "removable" | "network" | "cdrom";

// Réponse de GET /api/install/browse?path=… — l'explorateur de dossiers.
// path = dossier listé (null sur la liste des lecteurs), parent = "" sur
// un lecteur (C:\) pour remonter à cette liste, null quand on est tout en
// haut. dirs = sous-dossiers uniquement (jamais les fichiers).
export type BrowseData = {
    path: string | null;
    parent: string | null;
    dirs: { name: string; path: string; kind: BrowseEntryKind }[];
};
