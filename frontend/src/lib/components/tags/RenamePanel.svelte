<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";

    import Button from "$lib/components/ui/button/Button.svelte";
    import { sendJson } from "$lib/api/json";
    import type { MoveOutcome, RenamePreview } from "$lib/types/response/tags";

    // Renomme (ou range dans des dossiers) les fichiers selon un motif de tags.
    let { libraryId, files, dirty, ondone }: {
        libraryId: number;
        files: { path: string; tags: Record<string, string> }[];
        dirty: boolean;
        ondone: () => void;
    } = $props();

    const PRESETS = [
        "{track:02} - {title}",
        "{disc}-{track:02} - {title}",
        "{albumartist|artist}/{album}/{track:02} - {title}",
        "{albumartist|artist}/[{year} - ]{album}/{track:02} - {title}",
    ];

    const ISSUES: Record<string, string> = {
        missing_fields: $t("msg.champs_vides"),
        collision: $t("msg.deux_fichiers_vers_le_meme_nom"),
        occupied: $t("msg.destination_deja_prise"),
        chain: $t("msg.chaine_de_renommages"),
        empty: $t("msg.nom_vide"),
        known_in_library: $t("msg.deja_dans_la_bibliotheque"),
        sacd_image_track: $t("msg.piste_image_sacd"),
    };

    let pattern = $state(PRESETS[0]);
    let satellites = $state(true);
    let cleanup = $state(true);
    let preview = $state<RenamePreview | null>(null);
    let error = $state<string | null>(null);
    let busy = $state(false);
    let done = $state<string | null>(null);

    // Un « / » dans le motif range les fichiers dans des dossiers
    const restructure = $derived(pattern.includes("/"));

    async function check() {
        error = null;
        done = null;
        preview = null;
        busy = true;
        const { result } = await sendJson<string[]>("/api/tags/pattern", "POST", { pattern });
        if (!result?.valid) {
            error = result?.errors.pattern ?? $t("msg.motif_invalide");
            busy = false;
            return;
        }
        const res = await sendJson<RenamePreview>("/api/tags/rename/preview", "POST", { library_id: libraryId, files, pattern, restructure });
        preview = res.result?.data ?? null;
        error = res.error;
        busy = false;
    }

    async function apply() {
        if (!preview) return;
        busy = true;
        const moves = preview.moves.filter((m) => !m.blocked && !m.unchanged).map((m) => [m.from, m.to]);
        const { result, error: e } = await sendJson<MoveOutcome>("/api/tags/rename", "POST", {
            library_id: libraryId,
            pattern,
            restructure,
            moves,
            options: { satellites, cleanup_empty: cleanup },
        });
        busy = false;
        if (e || !result?.valid || !result.data) {
            error = e ?? Object.values(result?.errors ?? {})[0] ?? $t("msg.renommage_impossible");
            return;
        }
        done = `${result.data.succeeded} fichier(s) renommé(s)${result.data.failed.length ? $t("msg.p0_echec_s", { p0: result.data.failed.length }) : ""}. Annulable depuis le journal.`;
        preview = null;
        ondone();
    }
</script>

<section class="flex flex-col gap-3 p-4 rounded-xl border border-neutral-200/60 dark:border-neutral-800/60 text-xs">
    {#if dirty}
        <p class="text-amber-600">{$t("ui.des_modifications_ne_sont_pas_enregistre")}</p>
    {/if}
    <div class="flex gap-2">
        <input bind:value={pattern} list="rename-presets" class="flex-1 px-3 py-1.5 text-sm font-mono rounded-lg bg-neutral-100 dark:bg-neutral-800 outline-none" />
        <datalist id="rename-presets">{#each PRESETS as p (p)}<option value={p}></option>{/each}</datalist>
        <Button label={$t("settings.preview")} icon="lucide:eye" variant="ghost" loading={busy && !preview} onclick={check} />
    </div>
    <p class="text-neutral-500">{$t("server.tags_rename_help", { fields: "{title} {artist} {album} {albumartist} {year} {genre} {composer} {track:02} {disc}", alt: "{a|b}", opt: "[…]" })}</p>
    {#if restructure}
        <div class="flex gap-4">
            <label class="flex items-center gap-1.5"><input type="checkbox" bind:checked={satellites} class="accent-emerald-500" /> {$t("ui.deplacer_pochettes_et_lrc_avec")}</label>
            <label class="flex items-center gap-1.5"><input type="checkbox" bind:checked={cleanup} class="accent-emerald-500" /> {$t("ui.supprimer_les_dossiers_vides")}</label>
        </div>
    {/if}

    {#if error}<p class="text-red-500">{error}</p>{/if}
    {#if done}<p class="text-emerald-600">{done}</p>{/if}

    {#if preview}
        <div class="flex items-center gap-3">
            <span class="text-neutral-500">{$t("server.tags_rename_summary", { ready: preview.ready, blocked: preview.blocked, unchanged: preview.unchanged })}</span>
            <Button label={$t("server.tags_rename_n", { n: preview.ready })} icon="lucide:check" class="ml-auto" disabled={!preview.ready} loading={busy} onclick={apply} />
        </div>
        <ul class="flex flex-col max-h-72 overflow-y-auto scrollbar-app">
            {#each preview.moves as m (m.from)}
                <li class="flex items-center gap-2 py-1 border-t border-neutral-200/60 dark:border-neutral-800/60 {m.unchanged ? 'opacity-50' : ''}">
                    <span class="flex-1 truncate text-neutral-500" title={m.from}>{m.from_name}</span>
                    <Icon icon="lucide:arrow-right" width={12} class="text-neutral-400 shrink-0" />
                    <span class="flex-1 truncate {m.blocked ? 'text-red-500' : ''}" title={m.to}>{m.to_name}</span>
                    {#if m.blocked}<span class="text-red-500 shrink-0">{m.issues.map((i) => ISSUES[i] ?? i).join(", ")}{m.missing.length ? ` (${m.missing.join(", ")})` : ""}</span>{/if}
                </li>
            {/each}
        </ul>
    {/if}
</section>
