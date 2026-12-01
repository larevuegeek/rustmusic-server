// Enveloppe standard des réponses API — miroir de
// backend/src/utils/http/http_response.rs
export type HttpResponse<T> = {
    valid: boolean;
    data: T | null;
    errors: Record<string, string>;
    /** Pour les champs refusés : un code stable à traduire (`errors.<code>`), absent sans code. */
    codes?: Record<string, string>;
};
