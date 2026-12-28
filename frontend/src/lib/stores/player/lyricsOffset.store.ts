import { derived, get, writable } from "svelte/store";

import { player, playerTime } from "#lib/stores/player/player.store.ts";
import { roundedOffset, seekTarget, shownPosition } from "#lib/utils/lyricsOffset.ts";
import { readLocal, writeLocal } from "#lib/utils/storage.ts";

// Gardé par ce navigateur, pas par le profil : le téléphone sur une enceinte Bluetooth et le
// PC du bureau n'ont pas le même retard, et une page web ne connaît pas sa sortie audio.
const KEY = "rustmusic.lyrics_offset";

const writer = writable(roundedOffset(Number(readLocal(KEY, "0"))));
const clicked = writable<{ path: string | null; time: number } | null>(null);

const playing = () => {
    const s = get(player);
    return s.queue[s.index]?.path ?? null;
};

/** Le décalage de cet appareil (ms). */
export const lyricsOffset = {
    subscribe: writer.subscribe,
    set(ms: number) {
        const value = roundedOffset(ms);
        writer.set(value);
        writeLocal(KEY, String(value));
    },
};

/** L'instant des paroles pour une position de lecture (s). */
export const lyricsClock = derived([writer, clicked, player], ([$offset, $clicked, $player]) => {
    const at = $clicked && $clicked.path === ($player.queue[$player.index]?.path ?? null) ? $clicked.time : null;
    return (position: number) => shownPosition(position, $offset, at);
});

/** L'instant des paroles à l'écran (s). */
export const lyricsPosition = derived([lyricsClock, playerTime], ([$clock, $time]) => $clock($time.position));

/** Clic sur une ligne : elle s'allume tout de suite et s'entend depuis son début. */
export function seekLyrics(time: number) {
    clicked.set({ path: playing(), time });
    player.seek(seekTarget(time, get(writer)));
}
