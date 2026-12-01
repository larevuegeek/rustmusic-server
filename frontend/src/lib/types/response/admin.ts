// Types des réponses de /api/admin/* — miroirs de backend/src/response/admin/

// GET/PUT /api/admin/settings/mail : le mot de passe SMTP n'est jamais
// renvoyé, seule sa présence (`has_password`).
export type MailSettingsData = {
    smtp_host: string;
    smtp_port: number;
    smtp_user: string;
    has_password: boolean;
    from: string;
    public_url: string;
};

// GET /api/admin/users : un compte du serveur.
export type UserAdminData = {
    id: string;
    username: string;
    email: string | null;
    display_name: string | null;
    role: string | null;
    is_active: boolean;
    must_change_password: boolean;
    last_login_at: string | null;
    created_at: string;
};
