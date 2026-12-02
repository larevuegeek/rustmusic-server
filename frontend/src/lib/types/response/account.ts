// Types des réponses de /api/account/* — miroirs de
// backend/src/response/account/

export type UserData = {
    id: string;
    username: string;
    email: string;
    display_name: string | null;
    role: string | null;
    // Mot de passe provisoire posé par un administrateur : à changer d'abord.
    must_change_password: boolean;
};

export type ProfilData = {
    id: number;
    name: string;
    avatar: string | null;
    /** Icône d'avatar (config/profilIcons) ; null : l'initiale. L'image passe devant. */
    icon: string | null;
    color: string;
    role: string;
    is_active: boolean;
};

// Réponse de GET /api/account/me : le compte se connecte, le profil écoute.
export type MeData = {
    user: UserData;
    profils: ProfilData[];
};

// GET /api/auth/sessions : un appareil connecté.
export type SessionData = {
    id: string;
    client_name: string | null;
    browser: string | null;
    os: string | null;
    device_type: string | null;
    ip_address: string | null;
    created_at: string;
    last_used_at: string | null;
    current: boolean;
};

// GET /api/auth/history : une tentative de connexion.
export type LoginHistoryData = {
    attempted_name: string | null;
    status: "success" | "failed" | "blocked";
    failure_reason: string | null;
    ip_address: string | null;
    browser: string | null;
    os: string | null;
    created_at: string;
};

// Réponse de POST /api/auth/login : `two_factor` = le code est attendu.
export type LoginData = {
    two_factor: boolean;
    challenge: string | null;
};

// GET /api/auth/2fa
export type TwoFactorStatusData = {
    enabled: boolean;
    recovery_codes_left: number;
};

// POST /api/auth/2fa/setup
export type TwoFactorSetupData = {
    secret: string;
    uri: string;
    qr_svg: string;
};
