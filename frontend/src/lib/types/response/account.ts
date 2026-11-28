// Types des réponses de /api/account/* — miroirs de
// backend/src/response/account/

export type UserData = {
    id: string;
    username: string;
    email: string;
    display_name: string | null;
    role: string | null;
};

export type ProfilData = {
    id: number;
    name: string;
    avatar: string | null;
    color: string;
    role: string;
    is_active: boolean;
};

// Réponse de GET /api/account/me : le compte se connecte, le profil écoute.
export type MeData = {
    user: UserData;
    profils: ProfilData[];
};
