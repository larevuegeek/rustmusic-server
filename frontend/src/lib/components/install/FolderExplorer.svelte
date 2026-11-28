<script lang="ts">
    import Icon from "@iconify/svelte";
    import Button from "$lib/components/ui/button/Button.svelte";

    import type { HttpResponse } from "$lib/types/common/http-response";
    import type { BrowseData, BrowseEntryKind } from "$lib/types/request/install";

    // Icône par nature d'entrée (dossier, disque, USB, réseau, CD)
    const kindIcons: Record<BrowseEntryKind, string> = {
        dir: "lucide:folder",
        fixed: "lucide:hard-drive",
        removable: "lucide:usb",
        network: "lucide:network",
        cdrom: "lucide:disc",
    };

    let {
        onadd,
        token = "",
    }: {
        // Appelé quand l'utilisateur ajoute le dossier courant
        onadd: (path: string) => void,
        // Code d'installation, exigé par /api/install/browse
        token?: string,
    } = $props();

    let currentPath = $state<string | null>(null);
    let parent = $state<string | null>(null);
    let dirs = $state<BrowseData["dirs"]>([]);
    let loading = $state(false);
    let browseError = $state<string | null>(null);

    // path = null → la racine (les lecteurs sous Windows, / sous Unix)
    async function browse(path: string | null) {
        loading = true;
        browseError = null;

        try {
            const url = path
                ? `/api/install/browse?path=${encodeURIComponent(path)}`
                : "/api/install/browse";

            const res = await fetch(url, {
                headers: { "X-Install-Token": token },
            });

            if (!res.ok) {
                browseError = "Impossible de lister ce dossier.";
                return;
            }

            const result: HttpResponse<BrowseData> = await res.json();

            if (!result.valid || !result.data) {
                browseError = "Impossible de lister ce dossier.";
                return;
            }

            currentPath = result.data.path;
            parent = result.data.parent;
            dirs = result.data.dirs;
        } catch {
            browseError = "Le serveur ne répond pas.";
        } finally {
            loading = false;
        }
    }

    // Chargement initial : la racine
    browse(null);
</script>


<div
    class="flex flex-col
           rounded-xl overflow-hidden
           border
           border-neutral-200 dark:border-neutral-700
           bg-neutral-50 dark:bg-neutral-800/80"
>

    <!-- Barre de chemin -->
    <div
        class="flex items-center gap-2
               px-3 py-2
               border-b
               border-neutral-200/80 dark:border-neutral-700/80
               bg-white/60 dark:bg-neutral-900/40"
    >

        <Button
            icon="lucide:arrow-up"
            variant="ghost"
            size="sm"
            aria-label="Dossier parent"
            disabled={parent === null || loading}
            onclick={() => browse(parent)}
            class="shrink-0"
        />

        <p
            class="flex-1 min-w-0 truncate
                   text-xs font-medium
                   text-neutral-600 dark:text-neutral-300"
        >
            {currentPath ?? "Ordinateur"}
        </p>

        {#if loading}
            <Icon
                icon="lucide:loader-circle"
                width={14}
                class="shrink-0 animate-spin text-emerald-500"
            />
        {/if}

    </div>


    <!-- Liste des sous-dossiers -->
    <div class="h-44 overflow-y-auto scrollbar-app">

        {#if browseError}

            <p class="flex items-center gap-1.5 px-3 py-3 text-xs text-red-500">
                <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                {browseError}
            </p>

        {:else if dirs.length === 0 && !loading}

            <p class="px-3 py-3 text-xs text-neutral-400 dark:text-neutral-500">
                Aucun sous-dossier.
            </p>

        {:else}

            <ul class="p-1.5 flex flex-col gap-0.5">
                {#each dirs as dir}
                    <li>
                        <button
                            type="button"
                            onclick={() => browse(dir.path)}
                            class="w-full flex items-center gap-2.5
                                   px-2.5 py-1.5 rounded-lg
                                   text-left text-[13px]
                                   cursor-pointer

                                   text-neutral-700 dark:text-neutral-200
                                   hover:bg-neutral-100 dark:hover:bg-white/8

                                   transition-colors duration-150"
                        >
                            <Icon
                                icon={kindIcons[dir.kind] ?? "lucide:folder"}
                                width={15}
                                class="shrink-0 text-emerald-500/70"
                            />

                            <span class="truncate">{dir.name}</span>

                            <Icon
                                icon="lucide:chevron-right"
                                width={13}
                                class="ml-auto shrink-0 text-neutral-300 dark:text-neutral-600"
                            />
                        </button>
                    </li>
                {/each}
            </ul>

        {/if}

    </div>


    <!-- Action -->
    <div
        class="flex items-center justify-end
               px-3 py-2
               border-t
               border-neutral-200/80 dark:border-neutral-700/80
               bg-white/60 dark:bg-neutral-900/40"
    >
        <Button
            label="Ajouter ce dossier"
            icon="lucide:folder-plus"
            variant="soft"
            size="sm"
            disabled={currentPath === null || loading}
            onclick={() => currentPath && onadd(currentPath)}
        />
    </div>

</div>
