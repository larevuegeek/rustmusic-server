import { writable } from "svelte/store";

// Le profil d'écoute choisi sur cet appareil, persisté en localStorage :
// chaque appareil garde le sien (comme en 0.5). Envoyé au serveur dans
// l'en-tête X-Profil-Id par apiFetch ; null = premier profil du compte.
const STORAGE_KEY = "rustmusic.profil";

function load(): number | null {
    try {
        const value = Number(localStorage.getItem(STORAGE_KEY));
        return Number.isInteger(value) && value > 0 ? value : null;
    } catch {
        return null;
    }
}

const profilWriter = writable<number | null>(load());

profilWriter.subscribe((id) => {
    try {
        if (id === null) {
            localStorage.removeItem(STORAGE_KEY);
        } else {
            localStorage.setItem(STORAGE_KEY, String(id));
        }
    } catch {
        // stockage indisponible (navigation privée) : le choix ne survit pas
    }
});

export const activeProfil = {
    subscribe: profilWriter.subscribe,
    set: profilWriter.set,
};
