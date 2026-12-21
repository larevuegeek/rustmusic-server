<script lang="ts">
    // Cache de conversion (administrateurs) : les morceaux convertis pour les téléchargements
    // des applications (DSD → FLAC, pistes SACD, AAC…) gardés sur le serveur, servis ensuite
    // comme des fichiers (taille connue, reprise). Place occupée, réglages (dossier, taille
    // maximale, conversions simultanées), liste des fichiers, suppression.
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";

    import { t, tc } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import { formatSize } from "$lib/utils/format";
    import { formatDateTime } from "$lib/utils/date";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import Dialog from "$lib/components/ui/dialog/Dialog.svelte";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { fileLabel } from "$lib/utils/trackPath";
    import type { TranscodeCache, TranscodeCacheEntry } from "./+page";

    let { data } = $props();

    const API = "/api/admin/transcode-cache";
    const GIB = 1024 ** 3;

    let cache = $state<TranscodeCache | null>(untrack(() => data.cache));
    let loadError = $state<string | null>(untrack(() => data.loadError));
    let busy = $state<string | null>(null);

    // ─── Formulaire ───
    // Le dossier vide veut dire « celui par défaut » ; la taille se saisit en Go.
    const gigabytes = (bytes: number) => String(Math.round((bytes / GIB) * 100) / 100);

    let dir = $state("");
    let sizeGo = $state("");
    let parallel = $state("");
    let deleteOld = $state(false);
    let errors = $state<Record<string, string>>({});
    let saved = $state<string | null>(null);

    function fillForm(from: TranscodeCache) {
        dir = from.settings.default_dir ? "" : from.settings.dir;
        sizeGo = gigabytes(from.settings.max_bytes);
        parallel = String(from.settings.max_parallel);
        deleteOld = false;
    }
    untrack(() => {
        if (cache) fillForm(cache);
    });

    const currentDir = $derived(cache ? (cache.settings.default_dir ? "" : cache.settings.dir) : "");
    const dirChanged = $derived(dir.trim() !== currentDir);

    async function reload(page = cache?.entries.page ?? 1) {
        busy = "load";
        const { result, error } = await sendJson<TranscodeCache>(`${API}?page=${page}`);
        busy = null;
        loadError = error;
        if (result?.valid && result.data) {
            const first = cache === null;
            cache = result.data;
            if (first) fillForm(result.data);
        }
    }

    async function save(event: SubmitEvent) {
        event.preventDefault();
        errors = {};
        saved = null;

        const size = Number(sizeGo.trim().replace(",", "."));
        const workers = Number(parallel.trim());
        if (sizeGo.trim() === "" || !Number.isFinite(size) || size < 0) errors.max_bytes = $t("server.tc_invalid_size");
        if (!Number.isInteger(workers) || workers < 1 || workers > 64) errors.max_parallel = $t("server.tc_invalid_parallel");
        if (Object.keys(errors).length) return;

        busy = "save";
        const { result } = await sendOrToast<TranscodeCache>(API, "PUT", {
            dir: dir.trim(),
            max_bytes: Math.round(size * GIB),
            max_parallel: workers,
            delete_old: dirChanged && deleteOld,
        });
        busy = null;
        if (result?.valid && result.data) {
            cache = result.data;
            fillForm(result.data);
            saved = $t("msg.reglages_enregistres");
        }
    }

    // ─── Fichiers ───
    async function apply(key: string, url: string) {
        busy = key;
        const { result } = await sendOrToast<TranscodeCache>(url, "DELETE");
        busy = null;
        if (!result?.valid || !result.data) return;
        cache = result.data;
        // Dernier fichier d'une page retiré : la page d'avant.
        const { page, items, total } = result.data.entries;
        if (page > 1 && items.length === 0 && total > 0) await reload(page - 1);
    }

    function label(entry: TranscodeCacheEntry): string {
        if (entry.title) return entry.title;
        const name = fileLabel(entry.source_path);
        return name || $t("server.tc_unknown_track");
    }

    function remove(entry: TranscodeCacheEntry) {
        popinStore.open($t("server.tc_remove"), Dialog, {
            message: $t("server.tc_remove_confirm", { title: label(entry) }),
            confirmText: $t("common.delete"),
            cancelText: $t("common.cancel"),
            variant: "danger",
            onConfirm: () => apply(entry.key, `${API}/${entry.key}?page=${cache?.entries.page ?? 1}`),
        });
    }

    function clearAll() {
        popinStore.open($t("server.tc_clear"), Dialog, {
            message: $t("server.tc_clear_confirm", { count: cache?.usage.files ?? 0 }),
            confirmText: $t("server.tc_clear"),
            cancelText: $t("common.cancel"),
            variant: "danger",
            onConfirm: () => apply("clear", API),
        });
    }

    // ─── Affichage ───
    const percent = $derived(
        cache && cache.settings.max_bytes > 0 ? Math.min(100, (cache.usage.bytes / cache.settings.max_bytes) * 100) : 0,
    );
    const pages = $derived(cache ? Math.max(1, Math.ceil(cache.entries.total / cache.entries.per_page)) : 1);
    const plural = (count: number, one: string, many: string) => $tc(count, one, many, { count }, true);

    function details(entry: TranscodeCacheEntry): string {
        const parts = [entry.format.toUpperCase()];
        if (entry.bitrate) parts.push(`${Math.round(entry.bitrate / 1000)} kbit/s`);
        parts.push(formatSize(entry.size));
        parts.push($t("server.tc_last_used", { date: formatDateTime(entry.last_used_at) }));
        parts.push(plural(entry.hits, "server.tc_hits_one", "server.tc_hits_many"));
        return parts.join(" · ");
    }

    const iconBtn = "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:text-red-600 dark:hover:text-red-400 hover:bg-(--rg-s2)";
</script>

{#if !cache}
    <OptionGroup>
        <OptionBlock keywords="" class="flex items-center justify-between gap-3 flex-wrap px-5 py-4">
            <SettingsNotice error={loadError ?? $t("msg.operation_impossible")} />
            <GhostButton icon="material-symbols:refresh-rounded" label={$t("common.retry")} busy={busy === "load"} onclick={() => reload(1)} />
        </OptionBlock>
    </OptionGroup>
{:else}
    <!-- Place occupée -->
    <OptionGroup title={$t("server.tc_usage_title")}>
        <OptionBlock keywords="cache conversion place taille disque" class="flex flex-col gap-3 px-5 max-md:px-4 py-4">
            {#if cache.settings.max_bytes > 0}
                <div class="flex items-baseline justify-between gap-3 flex-wrap">
                    <p class="text-[15px] font-semibold text-(--rg-tx)">
                        {$t("server.tc_usage_of", { used: cache.usage.bytes ? formatSize(cache.usage.bytes) : "0", max: formatSize(cache.settings.max_bytes) })}
                    </p>
                    <span class="text-[13px] font-semibold tabular-nums text-(--rg-mu)">{Math.round(percent)} %</span>
                </div>
                <div
                    class="h-2 rounded-full bg-(--rg-champ) border border-(--rg-bd) overflow-hidden"
                    role="progressbar"
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={Math.round(percent)}
                    aria-label={$t("server.tc_usage_title")}
                >
                    <div class="h-full rounded-full transition-[width] duration-300 {percent >= 90 ? 'bg-(--rg-am)' : 'bg-(--rg-g)'}" style="width: {percent}%"></div>
                </div>
            {:else}
                <p class="flex items-start gap-2 text-[13px] text-(--rg-amtx)">
                    <Icon icon="material-symbols:info-outline-rounded" width="17" class="shrink-0 mt-px text-(--rg-am)" />{$t("server.tc_disabled")}
                </p>
            {/if}
            <p class="flex flex-wrap gap-x-3 gap-y-1 text-[13px] text-(--rg-mu)">
                <span>{plural(cache.usage.files, "server.tc_files_one", "server.tc_files_many")}</span>
                {#if cache.usage.free_bytes !== null}<span>{$t("server.tc_free", { free: formatSize(cache.usage.free_bytes) })}</span>{/if}
                <span>{$t("server.tc_active", { count: cache.usage.active_conversions })}</span>
            </p>
        </OptionBlock>
    </OptionGroup>

    <!-- Réglages -->
    <OptionGroup foldKey="server.transcode_cache_settings" title={$t("server.tc_settings_title")} hint={$t("server.tc_settings_hint")}>
        <OptionBlock keywords="cache conversion dossier taille go conversions simultanées" class="p-5 max-md:p-4">
            <form class="flex flex-col gap-4" onsubmit={save} novalidate>
                <SettingsField
                    label={$t("server.tc_dir")}
                    name="tc_dir"
                    placeholder={cache.settings.default_dir_path}
                    hint={dirChanged ? $t("server.tc_dir_change") : $t("server.tc_dir_hint", { path: cache.settings.default_dir_path })}
                    bind:value={dir}
                    error={errors.dir}
                    mono
                />
                {#if dirChanged}
                    <div class="flex items-center justify-between gap-4">
                        <span class="min-w-0">
                            <span class="block text-[14px] font-semibold text-(--rg-tx)">{$t("server.tc_delete_old")}</span>
                            <span class="block text-xs text-(--rg-mu)">{$t("server.tc_delete_old_hint")}</span>
                        </span>
                        <ToggleSwitch checked={deleteOld} label={$t("server.tc_delete_old")} onclick={() => (deleteOld = !deleteOld)} />
                    </div>
                {/if}
                <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                    <SettingsField
                        label={$t("server.tc_max_size")}
                        name="tc_max_size"
                        inputmode="numeric"
                        hint={$t("server.tc_max_size_hint")}
                        bind:value={sizeGo}
                        error={errors.max_bytes}
                        mono
                    />
                    <SettingsField
                        label={$t("server.tc_max_parallel")}
                        name="tc_max_parallel"
                        inputmode="numeric"
                        hint={$t("server.tc_max_parallel_hint", { count: cache.settings.default_max_parallel })}
                        bind:value={parallel}
                        error={errors.max_parallel}
                        mono
                    />
                </div>

                <SettingsNotice success={saved} />

                <div class="flex justify-end">
                    <SettingsButton type="submit" label={$t("ui.enregistrer")} icon="material-symbols:check-rounded" busy={busy === "save"} />
                </div>
            </form>
        </OptionBlock>
    </OptionGroup>

    <!-- Fichiers convertis -->
    <OptionGroup foldKey="server.transcode_cache_files" title={$t("server.tc_files_title")} hint={$t("server.tc_files_hint")}>
        {#snippet action()}
            <GhostButton
                danger
                icon="material-symbols:delete-sweep-outline-rounded"
                label={$t("server.tc_clear")}
                busy={busy === "clear"}
                disabled={cache?.usage.files === 0}
                onclick={clearAll}
            />
        {/snippet}

        {#each cache.entries.items as entry (entry.key)}
            <OptionBlock keywords="{entry.title ?? ''} {entry.artist ?? ''} {entry.album ?? ''} {entry.format}" class="flex items-center gap-3 px-5 max-md:px-4 py-3.5">
                <span class="shrink-0 w-12 h-7 flex items-center justify-center rounded-md bg-(--rg-gbg) text-(--rg-gtx) text-[11px] font-bold tracking-[0.06em]">
                    {entry.format.toUpperCase()}
                </span>
                <div class="flex-1 min-w-0 leading-[1.25]">
                    <p class="text-[15px] font-semibold text-(--rg-tx) truncate" title={entry.source_path}>{label(entry)}</p>
                    {#if entry.artist || entry.album}
                        <p class="mt-0.5 text-[13px] text-(--rg-sous) truncate">{[entry.artist, entry.album].filter(Boolean).join(" · ")}</p>
                    {/if}
                    <p class="mt-1 text-xs text-(--rg-mu) text-pretty">{details(entry)}</p>
                </div>
                <button
                    type="button"
                    class={iconBtn}
                    title={$t("server.tc_remove")}
                    aria-label={$t("server.tc_remove")}
                    disabled={busy === entry.key}
                    onclick={() => remove(entry)}
                >
                    <Icon
                        icon={busy === entry.key ? "material-symbols:progress-activity" : "material-symbols:delete-outline-rounded"}
                        width="18"
                        class={busy === entry.key ? "animate-spin" : ""}
                    />
                </button>
            </OptionBlock>
        {:else}
            <OptionBlock keywords="" class="px-5 py-4 text-[13px] text-(--rg-mu)">{$t("server.tc_empty")}</OptionBlock>
        {/each}

        {#if pages > 1}
            {@const from = (cache.entries.page - 1) * cache.entries.per_page + 1}
            <OptionBlock keywords="" class="flex items-center justify-between gap-3 px-5 max-md:px-4 py-3">
                <GhostButton
                    icon="material-symbols:chevron-left-rounded"
                    label={$t("server.tc_previous")}
                    disabled={cache.entries.page <= 1 || busy === "load"}
                    onclick={() => reload((cache?.entries.page ?? 2) - 1)}
                />
                <span class="text-[13px] tabular-nums text-(--rg-mu)">
                    {$t("server.tc_page", { from, to: from + cache.entries.items.length - 1, total: cache.entries.total })}
                </span>
                <GhostButton
                    icon="material-symbols:chevron-right-rounded"
                    label={$t("server.tc_next")}
                    disabled={cache.entries.page >= pages || busy === "load"}
                    onclick={() => reload((cache?.entries.page ?? 0) + 1)}
                />
            </OptionBlock>
        {/if}
    </OptionGroup>
{/if}
