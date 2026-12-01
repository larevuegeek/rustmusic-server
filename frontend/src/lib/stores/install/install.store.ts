import { writable } from "svelte/store";

// L'état du wizard d'installation, persisté en sessionStorage : un refresh
// reprend où on en était, la fermeture de l'onglet efface tout — le cycle
// de vie d'une installation. À nettoyer via clear() dès qu'elle réussit.
const STORAGE_KEY = "rustmusic.install";

export type InstallState = {
    token: string;
    currentStep: number;
    maxStepReached: number;
    form: {
        server: { name: string };
        admin: {
            username: string;
            email: string;
            password: string;
            password_confirm: string;
        };
        profil: { name: string };
        library: { name: string; paths: string[] };
    };
};

const initialState: InstallState = {
    token: "",
    currentStep: 0,
    maxStepReached: 0,
    form: {
        server: { name: "RustMusic Server" },
        admin: { username: "", email: "", password: "", password_confirm: "" },
        profil: { name: "" },
        library: { name: "", paths: [] },
    },
};

// Hydratation depuis sessionStorage (ssr = false : toujours en navigateur).
// structuredClone : l'état est muté en place par les bindings, il ne doit
// jamais partager de références avec initialState.
function load(): InstallState {
    try {
        const raw = sessionStorage.getItem(STORAGE_KEY);
        if (!raw) return structuredClone(initialState);

        const state: InstallState = { ...structuredClone(initialState), ...JSON.parse(raw) };

        //Le mot de passe n'est jamais gardé : passé l'étape Administrateur,
        //on y revient pour le retaper
        if (state.currentStep > 1) state.currentStep = 1;
        return state;
    } catch {
        return structuredClone(initialState);
    }
}

const installWriter = writable<InstallState>(load());

// Chaque mutation est persistée automatiquement, sauf le mot de passe : il ne
// quitte pas la mémoire de la page (ni rechargement ni onglet ne le retrouvent)
installWriter.subscribe((state) => {
    const admin = { ...state.form.admin, password: "", password_confirm: "" };
    sessionStorage.setItem(STORAGE_KEY, JSON.stringify({ ...state, form: { ...state.form, admin } }));
});

export const installStore = {
    subscribe: installWriter.subscribe,
    set: installWriter.set,
    update: installWriter.update,

    /// À appeler quand l'installation réussit : rien ne doit survivre,
    /// surtout pas le mot de passe.
    clear() {
        sessionStorage.removeItem(STORAGE_KEY);
        installWriter.set(structuredClone(initialState));
    },
};
