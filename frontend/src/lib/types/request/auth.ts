// Payloads des endpoints /api/auth/* — miroirs de backend/src/request/auth/

// POST /api/auth/login : `login` accepte le nom d'utilisateur ou l'email.
export type LoginData = {
    login: string;
    password: string;
};
