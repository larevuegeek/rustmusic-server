<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { goto, invalidateAll } from "$app/navigation";

    import Input from "$lib/components/ui/input/Input.svelte";
    import Button from "$lib/components/ui/button/Button.svelte";
    import Notice from "$lib/components/ui/alert/Notice.svelte";
    import FolderExplorer from "$lib/components/install/FolderExplorer.svelte";
    import { sendJson } from "$lib/api/json";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import type { Library } from "$lib/types/response/library";

    // Nouvelle bibliothèque : un nom et des dossiers du serveur, importés
    // aussitôt en tâche de fond.
    let name = $state("");
    let paths = $state<string[]>([]);
    let errors = $state<Record<string, string>>({});
    let notice = $state<string | null>(null);
    let saving = $state(false);

    function add(path: string) {
        if (!paths.includes(path)) {
            paths = [...paths, path];
        }
    }

    async function save(event: SubmitEvent) {
        event.preventDefault();
        errors = {};
        saving = true;

        const { result, error } = await sendJson<Library>("/api/libraries", "POST", { name, paths });
        saving = false;

        if (error || !result) {
            notice = error;
            return;
        }

        if (!result.valid || !result.data) {
            errors = result.errors;
            return;
        }

        popinStore.close();
        libraryStore.refresh();
        await invalidateAll();
        await goto(`/library/${result.data.id}/tracks`);
    }
</script>

<form class="flex flex-col gap-5" onsubmit={save} novalidate>
    <Input label={$t("forms.name")} name="library_name" icon="lucide:library" placeholder={$t("ui.ex_ma_musique_hi_res_vinyles")} required bind:value={name} error={errors.name} />

    <div class="flex flex-col gap-2">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-neutral-500 dark:text-neutral-400">{$t("ui.dossiers_musicaux")}</span>

        {#if paths.length > 0}
            <ul class="flex flex-col gap-1">
                {#each paths as path (path)}
                    <li class="flex items-center gap-2 px-3 py-2 rounded-lg bg-neutral-100 dark:bg-white/5 text-xs">
                        <Icon icon="lucide:folder" width={14} class="text-emerald-500 shrink-0" />
                        <span class="flex-1 truncate">{path}</span>
                        <button type="button" class="text-neutral-400 hover:text-red-500 cursor-pointer" aria-label={$t("mini.remove")} onclick={() => (paths = paths.filter((p) => p !== path))}>
                            <Icon icon="lucide:x" width={14} />
                        </button>
                    </li>
                {/each}
            </ul>
        {/if}

        <div class="h-64 rounded-xl border border-neutral-200 dark:border-neutral-700 overflow-hidden">
            <FolderExplorer endpoint="/api/admin/browse" onadd={add} />
        </div>
        {#if errors.paths}<p class="text-xs text-red-500">{errors.paths}</p>{/if}
    </div>

    <Notice error={notice} />

    <div class="flex justify-end gap-2">
        <Button label={$t("batch.cancel")} variant="ghost" onclick={() => popinStore.close()} />
        <Button type="submit" label={$t("ui.creer_et_importer")} icon="lucide:check" loading={saving} disabled={paths.length === 0} />
    </div>
</form>
