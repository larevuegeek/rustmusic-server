// Enveloppe standard des réponses API — miroir de
// backend/src/helper/http/http_response.rs
export type HttpResponse<T> = {
    valid: boolean;
    data: T | null;
    errors: Record<string, string>;
};
