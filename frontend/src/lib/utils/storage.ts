// localStorage sans risque (repris de la 0.4) : indisponible (mode privé, quota),
// on retombe sur la valeur par défaut.
export function readLocal(cle: string, defaut: string): string;
export function readLocal(cle: string, defaut: string | null): string | null;
export function readLocal(cle: string, defaut: string | null): string | null {
    try {
        return localStorage.getItem(cle) ?? defaut;
    } catch {
        return defaut;
    }
}

export function writeLocal(cle: string, valeur: string) {
    try {
        localStorage.setItem(cle, valeur);
    } catch {
        // Préférence perdue au rechargement, sans conséquence.
    }
}

/** Une valeur JSON retenue, ou `defaut` si elle est absente ou abîmée. */
export function readStored<T>(cle: string, defaut: T): T {
    try {
        return (JSON.parse(localStorage.getItem(cle) ?? "null") as T) ?? defaut;
    } catch {
        return defaut;
    }
}
