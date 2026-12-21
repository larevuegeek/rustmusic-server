import { get } from "svelte/store";
import { goto } from "$app/navigation";

import { t, tc } from "$lib/i18n/i18n";
import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import { refreshPlaylists } from "$lib/actions/playlist/PlaylistAction";
import { foundPlaylists } from "$lib/stores/playlist/foundPlaylists.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import { formatNumber } from "$lib/utils/format";
import { importTotals } from "$lib/utils/foundPlaylists";
import type { FoundImport, FoundNews } from "$lib/types/response/playlist";

// Les playlists trouvées pendant l'analyse (#116) : le message de fin, puis l'import.

/** Le temps de lire l'avis et de cliquer son bouton. */
const ACTION_MS = 10000;

/** « 1 playlist » ou « 5 playlists », avec le nombre écrit dans la langue. */
function counted(key: string, n: number): string {
    return get(tc)(n, `found_playlists.${key}_one`, `found_playlists.${key}_n`, { n: formatNumber(n) });
}

/** Le serveur ne rend chaque nouvelle qu'une fois : demander souvent ne répète rien. */
export async function announceFoundPlaylists(libraries: number[]) {
    for (const id of libraries) {
        const news = (await sendJson<FoundNews | null>(`/api/found-playlists/${id}/news`, "POST")).result?.data;
        if (!news) continue;
        const tr = get(t);
        toasts.push({
            type: "success",
            title: counted("title", news.count),
            message: news.folder ? tr("found_playlists.toast_text", { folder: news.folder }) : tr("found_playlists.toast_text_n"),
            duration: ACTION_MS,
            action: { label: tr("found_playlists.choose"), run: () => foundPlaylists.open(id) },
        });
    }
}

/** Importe les listes choisies ; rend vrai si le serveur l'a fait. */
export async function importFoundPlaylists(library: number, chosen: number[], refused: number[]): Promise<boolean> {
    const tr = get(t);
    const report = (await sendOrToast<FoundImport>(`/api/found-playlists/${library}/import`, "POST", { chosen, refused }, tr("found_playlists.menu"))).result?.data;
    if (!report) return false;
    if (report.skipped.length) {
        toasts.push({ type: "error", title: counted("not_imported", report.skipped.length), message: tr("found_playlists.skipped", { files: report.skipped.join(", ") }), duration: ACTION_MS });
    }
    const [first, ...others] = report.imported;
    if (first) {
        const { added, missing } = importTotals(report.imported);
        toasts.push({
            type: "success",
            title: others.length ? counted("imported", report.imported.length) : tr("found_playlists.imported_one", { name: first.name }),
            message: [counted("imported_found", added), missing ? counted("imported_missing", missing) : ""].filter(Boolean).join(" "),
            duration: ACTION_MS,
            action: {
                label: tr(others.length ? "found_playlists.open_lists" : "found_playlists.open_list"),
                run: () => void goto(others.length ? "/playlists" : `/playlists/${first.playlist_id}`),
            },
        });
    }
    await refreshPlaylists();
    return true;
}
