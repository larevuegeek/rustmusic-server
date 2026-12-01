<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { onMount } from "svelte";

    import Input from "$lib/components/ui/input/Input.svelte";
    import Button from "$lib/components/ui/button/Button.svelte";
    import Notice from "$lib/components/ui/alert/Notice.svelte";
    import CoverSearch from "$lib/components/tags/CoverSearch.svelte";
    import { sendJson } from "$lib/api/json";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import { runBatch } from "$lib/components/tags/batch";
    import type { EditableTags, EmbeddedImage, StagedImage, TagEditPayload, TagField, WorkshopTrack } from "$lib/types/response/tags";

    // Modifier les tags d'un fichier, ou les champs communs de plusieurs.
    let { paths, onsaved = null }: { paths: string[]; onsaved?: (() => void) | null } = $props();

    const FIELDS: { key: TagField; label: string; wide?: boolean }[] = [
        { key: "title", label: $t("msg.titre"), wide: true },
        { key: "artist", label: $t("msg.artiste") },
        { key: "album_artist", label: $t("msg.artiste_de_l_album") },
        { key: "album", label: $t("msg.album"), wide: true },
        { key: "year", label: $t("msg.annee") },
        { key: "genre", label: $t("msg.genre") },
        { key: "track_number", label: $t("msg.piste") },
        { key: "total_tracks", label: $t("msg.pistes") },
        { key: "disc_number", label: $t("msg.disque") },
        { key: "total_discs", label: $t("msg.disques") },
        { key: "composer", label: $t("msg.compositeur"), wide: true },
        { key: "comment", label: $t("msg.commentaire"), wide: true },
    ];

    const single = $derived(paths.length === 1);

    let loading = $state(true);
    let saving = $state(false);
    let notice = $state<string | null>(null);
    let progress = $state<string | null>(null);

    // Valeurs de départ (communes à tous les fichiers, sinon vides) et saisies
    let initial = $state<Record<string, string>>({});
    let form = $state<Record<string, string>>({});
    let mixed = $state<Set<string>>(new Set());

    let images = $state<EmbeddedImage[]>([]);
    let newCover = $state<StagedImage | null>(null);
    let searching = $state(false);

    const cover = $derived(newCover?.src ?? images.find((i) => i.is_cover)?.src ?? null);

    onMount(async () => {
        const { result, error } = await sendJson<WorkshopTrack[]>("/api/tags/workshop", "POST", { paths });
        const tracks = result?.data ?? [];
        if (error || !tracks.length) notice = error ?? $t("msg.lecture_des_tags_impossible");

        for (const { key } of FIELDS) {
            const values = new Set(tracks.map((t) => String(t.tags[key as keyof EditableTags] ?? "")));
            const common = values.size === 1 ? [...values][0] : "";
            if (values.size > 1) mixed.add(key);
            initial[key] = common;
            form[key] = common;
        }

        if (paths.length === 1) {
            const res = await sendJson<EmbeddedImage[]>(`/api/tags/images?path=${encodeURIComponent(paths[0])}`);
            images = res.result?.data ?? [];
        }
        loading = false;
    });

    async function upload(event: Event) {
        const file = (event.target as HTMLInputElement).files?.[0];
        if (!file) return;
        const body = new FormData();
        body.append("file", file);
        const { result, error } = await sendJson<StagedImage>("/api/tags/image", "POST", body);
        if (error || !result?.valid || !result.data) {
            notice = error ?? Object.values(result?.errors ?? {})[0] ?? $t("msg.image_refusee");
            return;
        }
        newCover = result.data;
    }

    async function pick(url: string) {
        searching = false;
        const { result, error } = await sendJson<StagedImage>("/api/tags/image/url", "POST", { url });
        if (error || !result?.valid || !result.data) {
            notice = error ?? Object.values(result?.errors ?? {})[0] ?? $t("msg.image_refusee");
            return;
        }
        newCover = result.data;
    }

    // Seuls les champs modifiés partent : absent = inchangé, vide = effacé
    function payload(): TagEditPayload {
        const edit: TagEditPayload = {};
        for (const { key } of FIELDS) {
            if (form[key].trim() !== initial[key].trim()) edit[key] = form[key].trim();
        }
        if (newCover) edit.cover = { path: newCover.path, picture_type: 3 };
        return edit;
    }

    async function save(event: SubmitEvent) {
        event.preventDefault();
        notice = null;
        const edit = payload();
        if (!Object.keys(edit).length) {
            popinStore.close();
            return;
        }

        saving = true;
        if (single) {
            const { result, error } = await sendJson("/api/tags", "PUT", { path: paths[0], edit });
            saving = false;
            if (error || !result?.valid) {
                notice = error ?? $t("msg.ecriture_impossible");
                return;
            }
        } else {
            const report = await runBatch("/api/tags/batch", { paths, edit }, (p) => (progress = `${p.done} / ${p.total}`));
            saving = false;
            progress = null;
            if (!report || report.failures.length) {
                notice = report ? $t("msg.p0_fichier_s_non_modifie_s_p1", { p0: report.failures.length, p1: report.failures[0].error }) : $t("msg.ecriture_impossible");
                onsaved?.();
                return;
            }
        }

        popinStore.close();
        onsaved?.();
    }
</script>

{#if loading}
    <div class="py-10 flex justify-center text-neutral-400"><Icon icon="lucide:loader-circle" width={22} class="animate-spin" /></div>
{:else}
    <form class="flex flex-col gap-5" onsubmit={save} novalidate>
        <div class="flex gap-4 items-start">
            <div class="w-28 shrink-0 flex flex-col gap-2">
                <div class="w-28 h-28 rounded-xl overflow-hidden bg-neutral-100 dark:bg-neutral-800 flex items-center justify-center">
                    {#if cover}<img src={cover} alt={$t("columns.cover")} class="w-full h-full object-cover" />{:else}<Icon icon="lucide:disc-3" width={32} class="text-neutral-400" />{/if}
                </div>
                <label class="text-[11px] text-center cursor-pointer text-emerald-600 hover:underline">
                    {$t("ui.envoyer_une_image")}
                    <input type="file" accept="image/*" class="hidden" onchange={upload} />
                </label>
                <button type="button" class="text-[11px] text-emerald-600 hover:underline cursor-pointer" onclick={() => (searching = !searching)}>{$t("ui.chercher_en_ligne")}</button>
            </div>

            <div class="flex-1 grid grid-cols-2 gap-3">
                {#each FIELDS as field (field.key)}
                    <Input
                        label={field.label}
                        name="tag_{field.key}"
                        class={field.wide ? "col-span-2" : ""}
                        placeholder={mixed.has(field.key) ? $t("msg.valeurs_multiples") : null}
                        bind:value={form[field.key]}
                    />
                {/each}
            </div>
        </div>

        {#if searching}
            <CoverSearch query={[form.artist || form.album_artist, form.album].filter(Boolean).join(" ")} onpick={pick} />
        {/if}

        {#if !single}
            <p class="text-xs text-neutral-500">{$t("server.tags_multi_hint", { n: paths.length })}</p>
        {/if}

        <Notice error={notice} />

        <div class="flex justify-end items-center gap-2">
            {#if progress}<span class="text-xs tabular-nums text-neutral-500 mr-auto">{progress}</span>{/if}
            <Button label={$t("batch.cancel")} variant="ghost" onclick={() => popinStore.close()} />
            <Button type="submit" label={$t("ui.enregistrer")} icon="lucide:check" loading={saving} />
        </div>
    </form>
{/if}
