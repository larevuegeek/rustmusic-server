<script lang="ts">
    // Corriger un morceau sans tags depuis le lecteur : les champs arrivent remplis par
    // ce que disent le nom du fichier et ses dossiers, et les autres morceaux incomplets
    // du même dossier peuvent recevoir le même artiste, album et année d'un seul geste.
    import Icon from "@iconify/svelte";
    import { onMount } from "svelte";
    import { slide } from "svelte/transition";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
    import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
    import { runBatch } from "$lib/components/tags/batch";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
    import { tagWorkshop } from "$lib/stores/library/tagWorkshop.store";
    import { player } from "$lib/stores/player/player.store";
    import { guessTagsFromPath, type PathGuess } from "$lib/utils/pathTags";
    import type { LibraryDir, TrackListRow } from "$lib/types/response/library";
    import type { TagField, WorkshopTrack } from "$lib/types/response/tags";

    let { path, libraryId, thumbnail = null }: { path: string; libraryId: number; thumbnail?: string | null } = $props();

    type Field = "title" | "artist" | "album_artist" | "album" | "year" | "track_number" | "genre";
    const FIELDS: { key: Field; label: string; wide?: boolean; narrow?: boolean }[] = [
        { key: "title", label: $t("msg.titre"), wide: true },
        { key: "artist", label: $t("msg.artiste") },
        { key: "album_artist", label: $t("msg.artiste_de_l_album") },
        { key: "album", label: $t("msg.album"), wide: true },
        { key: "year", label: $t("msg.annee"), narrow: true },
        { key: "track_number", label: $t("msg.piste"), narrow: true },
        { key: "genre", label: $t("msg.genre") },
    ];
    /** Ce que reçoivent aussi les voisins du dossier. */
    const SHARED: Field[] = ["artist", "album_artist", "album", "year", "genre"];

    type Values = Record<Field, string>;
    type Sibling = { path: string; name: string; original: Values; title: string; track: string; on: boolean };

    const sep = $derived(path.includes("\\") ? "\\" : "/");
    const dir = $derived(path.slice(0, path.lastIndexOf(sep)));
    const fileName = $derived(path.slice(path.lastIndexOf(sep) + 1));

    let loading = $state(true);
    let saving = $state(false);
    let progress = $state<string | null>(null);
    let error = $state<string | null>(null);
    let roots: string[] = [];
    let crumbs = $state<string[]>([]);

    let original = $state<Values>({} as Values);
    let form = $state<Values>({} as Values);
    let suggested = $state<Set<Field>>(new Set());
    let siblings = $state<Sibling[]>([]);
    let fixSiblings = $state(true);
    /** Tous les fichiers du dossier, pour l'atelier. */
    let folderPaths: string[] = [];

    const valuesOf = (tags: WorkshopTrack["tags"] | undefined) =>
        Object.fromEntries(FIELDS.map(({ key }) => [key, tags?.[key as TagField] == null ? "" : String(tags[key as TagField])])) as Values;
    const missing = (v: Values) => !v.title.trim() || !v.artist.trim() || !v.album.trim();

    onMount(async () => {
        const [dirs, folder] = await Promise.all([
            sendJson<LibraryDir[]>(`/api/libraries/${libraryId}/dirs`),
            sendJson<TrackListRow[]>(`/api/libraries/${libraryId}/folder-tracks?path=${encodeURIComponent(dir)}`),
        ]);
        roots = (dirs.result?.data ?? []).map((d) => d.path);
        const root = roots.find((r) => dir.toLowerCase().startsWith(r.replace(/[\\/]+$/, "").toLowerCase()));
        crumbs = (root ? dir.slice(root.replace(/[\\/]+$/, "").length) : dir).split(/[\\/]/).filter(Boolean).slice(-3);

        // Les fichiers posés à côté (pas ceux des sous-dossiers).
        folderPaths = [path, ...(folder.result?.data ?? []).map((t) => t.path).filter((p) => p !== path && p.slice(0, p.lastIndexOf(sep)) === dir)].slice(0, 300);

        const { result, error: e } = await sendJson<WorkshopTrack[]>("/api/tags/workshop", "POST", { paths: folderPaths });
        const tracks = new Map((result?.data ?? []).map((tr) => [tr.path, tr]));
        const self = tracks.get(path);
        if (e || !self?.readable) error = e ?? $t("msg.lecture_des_tags_impossible");
        else if (!self.writable) error = $t("msg.format_non_reinscriptible");

        // Ce morceau : son tag s'il existe, sinon la suggestion.
        const guess = guessTagsFromPath(path, roots);
        original = valuesOf(self?.tags);
        const next = { ...original };
        const fromGuess = new Set<Field>();
        for (const { key } of FIELDS) {
            const g = guess[key as keyof PathGuess];
            if (!next[key].trim() && g) {
                next[key] = g;
                fromGuess.add(key);
            }
        }
        form = next;
        suggested = fromGuess;

        // Les voisins incomplets, chacun avec le titre et le numéro de son nom de fichier.
        siblings = folderPaths
            .slice(1)
            .map((p) => tracks.get(p))
            .filter((tr): tr is WorkshopTrack => !!tr && tr.readable && tr.writable && missing(valuesOf(tr.tags)))
            .map((tr) => {
                const v = valuesOf(tr.tags);
                const g = guessTagsFromPath(tr.path, roots);
                return { path: tr.path, name: tr.path.slice(tr.path.lastIndexOf(sep) + 1), original: v, title: v.title || g.title || "", track: v.track_number || g.track_number || "", on: true };
            })
            .sort((a, b) => (Number(a.track) || 999) - (Number(b.track) || 999) || a.name.localeCompare(b.name));
        loading = false;
    });

    const chosen = $derived(fixSiblings ? siblings.filter((s) => s.on) : []);
    const allOn = $derived(siblings.length > 0 && siblings.every((s) => s.on));

    function edits() {
        const items: { path: string; edit: Partial<Record<TagField, string>> }[] = [];
        const own = Object.fromEntries(FIELDS.filter(({ key }) => form[key].trim() !== original[key].trim()).map(({ key }) => [key, form[key].trim()]));
        if (Object.keys(own).length) items.push({ path, edit: own });
        for (const s of chosen) {
            const edit: Partial<Record<TagField, string>> = {};
            // Les champs du dossier ne remplacent pas ce que le voisin a déjà.
            for (const key of SHARED) if (!s.original[key].trim() && form[key].trim()) edit[key] = form[key].trim();
            if (s.title.trim() !== s.original.title.trim()) edit.title = s.title.trim();
            if (s.track.trim() !== s.original.track_number.trim()) edit.track_number = s.track.trim();
            if (Object.keys(edit).length) items.push({ path: s.path, edit });
        }
        return items;
    }
    const count = $derived(loading ? 0 : edits().length);

    async function save() {
        const items = edits();
        if (!items.length || saving) return;
        saving = true;
        error = null;
        const report = await runBatch("/api/tags/each", { items }, (p) => (progress = `${p.done} / ${p.total}`));
        saving = false;
        progress = null;
        if (!report) {
            error = $t("msg.ecriture_impossible");
            return;
        }
        await player.refreshTracks(items.map((i) => i.path));
        if (report.failures.length) {
            error = $t("msg.p0_fichier_s_non_modifie_s_p1", { p0: report.failures.length, p1: report.failures[0].error });
            return;
        }
        toasts.push({ type: "success", title: $t("track_fix.saved", { n: items.length }) });
        popinStore.close();
    }

    function openWorkshop() {
        tagWorkshop.set({ paths: folderPaths, label: crumbs.at(-1) ?? fileName, from: page.url.pathname + page.url.search });
        popinStore.close();
        goto(`/library/${libraryId}/tags`);
    }

    const champ = "w-full h-10 px-3 rounded-[10px] border bg-(--rg-champ) text-[14px] text-(--rg-tx) outline-none transition-colors placeholder:text-(--rg-mu2) focus:border-(--rg-g) focus:ring-0";
</script>

{#if loading}
    <div class="py-16 flex justify-center text-(--rg-mu)"><Icon icon="material-symbols:progress-activity" width="26" class="animate-spin" /></div>
{:else}
    <div class="flex flex-col min-h-0 max-h-[78vh]">
        <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app px-6 pt-5 pb-4 flex flex-col gap-5">
            <!-- Le fichier tel qu'il est rangé : c'est de là que viennent les suggestions. -->
            <div class="flex items-center gap-4 p-3 pr-4 rounded-2xl border border-(--rg-bd) bg-[linear-gradient(135deg,var(--rg-gbg),transparent_70%)]">
                <span class="relative w-16 h-16 shrink-0 rounded-xl overflow-hidden bg-(--rg-s2) shadow-[0_6px_18px_rgba(0,0,0,0.35)]">
                    {#if thumbnail}<CoverImg path={thumbnail} alt="" class="w-16 h-16" />{:else}<Icon icon="material-symbols:music-note-rounded" width="28" class="absolute inset-0 m-auto text-(--rg-mu2)" />{/if}
                </span>
                <div class="min-w-0 flex-1">
                    <p class="flex items-center gap-1 text-[12px] text-(--rg-mu) truncate">
                        <Icon icon="material-symbols:folder-outline-rounded" width="15" class="shrink-0" />
                        {#each crumbs as c, i (i)}{#if i > 0}<Icon icon="material-symbols:chevron-right-rounded" width="14" class="shrink-0 text-(--rg-mu2)" />{/if}<span class="truncate {i === crumbs.length - 1 ? 'text-(--rg-tx2) font-semibold' : ''}">{c}</span>{/each}
                    </p>
                    <p class="mt-1 font-mono text-[12.5px] text-(--rg-tx) truncate" title={path}>{fileName}</p>
                    {#if suggested.size}
                        <p class="mt-1.5 inline-flex items-center gap-1.5 h-6 px-2 rounded-full bg-(--rg-gbg) border border-(--rg-gbd) text-[11.5px] font-semibold text-(--rg-gtx)">
                            <Icon icon="material-symbols:auto-awesome-outline-rounded" width="14" />{$t("track_fix.suggested_from_path", { n: suggested.size })}
                        </p>
                    {/if}
                </div>
            </div>

            <!-- Ce morceau -->
            <section>
                <h3 class="mb-2.5 text-[11px] font-bold uppercase tracking-widest text-(--rg-mu)">{$t("track_fix.this_track")}</h3>
                <div class="grid grid-cols-6 gap-x-3 gap-y-3">
                    {#each FIELDS as f (f.key)}
                        {@const guessed = suggested.has(f.key) && form[f.key] !== original[f.key]}
                        <label class="flex flex-col gap-1 {f.wide ? 'col-span-6' : f.narrow ? 'col-span-3 sm:col-span-1' : f.key === 'genre' ? 'col-span-6 sm:col-span-4' : 'col-span-6 sm:col-span-3'}">
                            <span class="flex items-center gap-1.5 text-[12px] font-semibold text-(--rg-tx2)">
                                {f.label}
                                {#if guessed}<Icon icon="material-symbols:auto-awesome-outline-rounded" width="13" class="text-(--rg-gtx)" aria-label={$t("track_fix.suggested")} />{/if}
                            </span>
                            <input bind:value={form[f.key]} name="fix_{f.key}" inputmode={f.narrow ? "numeric" : undefined}
                                   placeholder={f.key === "title" || f.key === "artist" || f.key === "album" ? $t("workshop.missing") : ""}
                                   class="{champ} {f.narrow ? 'tabular-nums text-center' : ''} {guessed ? 'border-(--rg-gbd) text-(--rg-gtx)' : 'border-(--rg-bd)'}" />
                        </label>
                    {/each}
                </div>
            </section>

            <!-- Les voisins du dossier -->
            {#if siblings.length}
                <section class="rounded-2xl border {fixSiblings ? 'border-(--rg-gbd)' : 'border-(--rg-bd)'} transition-colors">
                    <div class="flex items-start gap-3 p-4">
                        <span class="w-9 h-9 shrink-0 rounded-[10px] flex items-center justify-center {fixSiblings ? 'bg-(--rg-gbg) text-(--rg-gtx)' : 'bg-(--rg-s2) text-(--rg-mu)'}">
                            <Icon icon="material-symbols:folder-copy-outline-rounded" width="20" />
                        </span>
                        <div class="flex-1 min-w-0">
                            <p class="text-[14px] font-bold text-(--rg-tx)">{$t("track_fix.siblings_title", { n: siblings.length })}</p>
                            <p class="mt-0.5 text-[12.5px] text-(--rg-mu)">{$t("track_fix.siblings_desc")}</p>
                        </div>
                        <ToggleSwitch checked={fixSiblings} onclick={() => (fixSiblings = !fixSiblings)} label={$t("track_fix.siblings_title", { n: siblings.length })} size="sm" />
                    </div>
                    {#if fixSiblings}
                        <div transition:slide={{ duration: 160 }} class="border-t border-(--rg-bd)">
                            <div class="flex items-center gap-3 px-4 h-9 text-[11px] font-bold uppercase tracking-[0.08em] text-(--rg-mu2)">
                                <input type="checkbox" class="checkbox-app" checked={allOn} onchange={() => { const v = !allOn; siblings.forEach((s) => (s.on = v)); }} aria-label={$t("workshop.select_all")} />
                                <span class="w-12 text-center">{$t("workshop.col_track")}</span>
                                <span class="flex-1">{$t("msg.titre")}</span>
                            </div>
                            <ul class="max-h-64 overflow-y-auto scrollbar-app pb-2">
                                {#each siblings as s (s.path)}
                                    <li class="flex items-center gap-3 px-4 py-1 {s.on ? '' : 'opacity-50'}">
                                        <input type="checkbox" class="checkbox-app" bind:checked={s.on} aria-label={s.name} />
                                        <input bind:value={s.track} disabled={!s.on} inputmode="numeric" class="{champ} border-(--rg-bd) w-12! h-8.5 px-1 text-center tabular-nums" aria-label={$t("workshop.col_track")} />
                                        <span class="flex-1 min-w-0 flex flex-col">
                                            <input bind:value={s.title} disabled={!s.on} class="{champ} border-(--rg-bd) h-8.5" aria-label={$t("msg.titre")} />
                                            <span class="mt-0.5 px-1 font-mono text-[10.5px] text-(--rg-mu2) truncate" title={s.path}>{s.name}</span>
                                        </span>
                                    </li>
                                {/each}
                            </ul>
                        </div>
                    {/if}
                </section>
            {/if}

            {#if error}
                <p class="flex items-center gap-2 px-3.5 py-2.5 rounded-xl border border-red-500/30 bg-red-500/10 text-[13px] text-red-500 dark:text-red-400">
                    <Icon icon="material-symbols:error-outline-rounded" width="18" class="shrink-0" />{error}
                </p>
            {/if}
        </div>

        <footer class="shrink-0 flex flex-wrap items-center gap-2 px-6 py-4 border-t border-(--rg-bd) bg-(--rg-carte)/50">
            <button type="button" onclick={openWorkshop}
                    class="h-10 px-3 rounded-[10px] flex items-center gap-2 text-[13.5px] font-semibold cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-s2) hover:text-(--rg-tx)">
                <Icon icon="material-symbols:table-edit-outline-rounded" width="19" class="text-(--rg-mu)" />{$t("track_fix.open_workshop")}
            </button>
            <span class="flex-1"></span>
            {#if progress}<span class="font-mono text-xs tabular-nums text-(--rg-mu)">{progress}</span>{/if}
            <button type="button" onclick={() => popinStore.close()}
                    class="h-10 px-4 rounded-[10px] text-[13.5px] font-semibold cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-s2) hover:text-(--rg-tx)">{$t("batch.cancel")}</button>
            <button type="button" onclick={save} disabled={count === 0 || saving}
                    class="h-10 pl-3 pr-4 rounded-[10px] flex items-center gap-2 text-[14px] font-extrabold whitespace-nowrap cursor-pointer transition
                           bg-(--rg-g) text-(--rg-on-g) hover:brightness-110
                           disabled:bg-(--rg-carte) disabled:text-(--rg-mu2) disabled:border disabled:border-(--rg-bd) disabled:cursor-default disabled:hover:brightness-100">
                <Icon icon={saving ? "material-symbols:progress-activity" : "material-symbols:check-rounded"} width="20" class={saving ? "animate-spin" : ""} />
                {count > 1 ? $t("track_fix.save_n", { n: count }) : $t("ui.enregistrer")}
            </button>
        </footer>
    </div>
{/if}
