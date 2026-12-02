<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { goto, invalidateAll } from "$app/navigation";

    import InstallField from "$lib/components/install/InstallField.svelte";
    import InstallFolderExplorer from "$lib/components/install/InstallFolderExplorer.svelte";
    import InstallButton from "$lib/components/install/InstallButton.svelte";
    import Notice from "$lib/components/ui/alert/Notice.svelte";
    import { sendJson } from "$lib/api/json";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import type { Library } from "$lib/types/response/library";

    // Nouvelle bibliothèque, au modèle de l'assistant d'installation : un nom et des
    // dossiers du serveur, importés aussitôt en tâche de fond.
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
        notice = null;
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
    <!-- L'autocomplétion du navigateur (noms déjà tapés) n'a rien à faire ici -->
    <InstallField
        label={$t("popins.library_name")}
        name="library_name"
        icon="lucide:library"
        placeholder={$t("ui.ex_ma_musique_hi_res_vinyles")}
        autocomplete="off"
        required
        bind:value={name}
        error={errors.name}
    />

    <div class="flex flex-col gap-2">
        <span id="library_folders_label" class="text-xs font-medium text-neutral-600 dark:text-[#D5DBD7]">
            {$t("ui.dossiers_musicaux")} <span aria-hidden="true" class="text-green-500">*</span>
        </span>

        <div class="h-72 flex flex-col">
            <InstallFolderExplorer endpoint="/api/admin/browse" labelledby="library_folders_label" onadd={add} error={errors.paths} />
        </div>

        {#if errors.paths}
            <p class="flex items-center gap-1.5 text-xs text-red-500 dark:text-red-400">
                <Icon icon="lucide:circle-alert" width={13} class="shrink-0" />
                {errors.paths}
            </p>
        {/if}

        <!-- Dossiers retenus -->
        {#if paths.length > 0}
            <ul class="flex flex-wrap gap-2 max-h-24 overflow-y-auto scrollbar-app">
                {#each paths as path (path)}
                    <li class="flex items-center gap-2 h-9 min-w-0 max-w-full pl-3 pr-1 rounded-xl text-[13px] font-medium border border-green-500/25 bg-green-500/8 text-neutral-800 dark:text-neutral-100">
                        <Icon icon="lucide:folder-check" width={15} class="shrink-0 text-green-600 dark:text-green-400" />
                        <span class="min-w-0 truncate" title={path}>{path}</span>
                        <button
                            type="button"
                            aria-label={$t("ui.retirer_ce_dossier")}
                            onclick={() => (paths = paths.filter((p) => p !== path))}
                            class="size-7 shrink-0 rounded-lg flex items-center justify-center cursor-pointer transition-colors
                                   text-neutral-400 hover:text-red-500 hover:bg-red-500/10 dark:text-white/40 dark:hover:text-red-400"
                        >
                            <Icon icon="lucide:x" width={14} />
                        </button>
                    </li>
                {/each}
            </ul>
        {/if}
    </div>

    <Notice error={notice} />

    <div class="flex flex-wrap items-center justify-end gap-3 pt-1">
        <InstallButton variant="ghost" label={$t("batch.cancel")} onclick={() => popinStore.close()} />
        <InstallButton type="submit" label={$t("ui.creer_et_importer")} icon="lucide:check" loading={saving} disabled={paths.length === 0 || !name.trim()} />
    </div>
</form>
