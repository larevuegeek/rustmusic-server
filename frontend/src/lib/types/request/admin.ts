// Payloads des endpoints /api/admin/* — miroirs de backend/src/request/admin/

// PUT /api/admin/settings/mail. `smtp_password` vide = mot de passe conservé.
export type MailSettingsForm = {
    smtp_host: string;
    smtp_port: number;
    smtp_user: string;
    smtp_password: string;
    from: string;
    public_url: string;
};
