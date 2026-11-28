import { writable } from "svelte/store";

export type LibraryState = {
    librarySelected: any,
    libraries: any[],
    isLoading: boolean,
    isImporting: boolean,
}

const initialState: LibraryState = {
    librarySelected: null,
    libraries: [],
    isLoading: false,
    isImporting: false
}

const libraryWriter = writable<LibraryState>(initialState);



export const libraryStore = {
    subscribe: libraryWriter.subscribe,
};

