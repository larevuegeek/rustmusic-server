<script lang="ts">
    // Tâches du serveur en cours (import, scan, pochettes, portraits, lot de tags), posées
    // au bout de la ligne d'état du lecteur comme dans la 0.4. Annulables au survol.
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { slide, fade } from "svelte/transition";

    import { sendOrToast } from "$lib/api/notify";
    import { libraryStore } from "$lib/stores/library/library.store";
    import { artistCheck } from "$lib/stores/library/artistCheck.store";
    import { motion } from "$lib/utils/motion";

    type Task = { id: string; label: string; icon: string; total: number; percent: number; detail: string | null; cancel: string | null };

    const pct = (current: number, total: number) => (total > 0 ? Math.min(100, Math.round((current * 100) / total)) : 0);

    // Les tâches en cours, d'après le dernier événement de chacune (GET /api/libraries/tasks)
    const activeTasks = $derived.by(() => {
        const tasks = $libraryStore.tasks;
        if (!tasks) return [] as Task[];
        const list: Task[] = [];

        if (tasks.running && tasks["import-progress"]) {
            const p = tasks["import-progress"];
            list.push({ id: "import", label: $t("msg.import"), icon: "lucide:folder-sync", total: p.total, percent: Math.round(p.percent), detail: p.file_name, cancel: "/api/libraries/scan/cancel" });
        } else if (tasks.running && tasks["rescan-progress"]) {
            const p = tasks["rescan-progress"];
            list.push({ id: "rescan", label: $t("msg.analyse_de_p0", { p0: tasks["rescan-start"]?.library_name ?? $t("msg.la_bibliotheque") }), icon: "lucide:refresh-cw", total: p.total, percent: pct(p.current, p.total), detail: p.file_name || null, cancel: "/api/libraries/scan/cancel" });
        } else if (tasks.running) {
            list.push({ id: "scan", label: $t("msg.recherche_des_fichiers"), icon: "lucide:folder-search", total: 0, percent: 0, detail: null, cancel: "/api/libraries/scan/cancel" });
        }

        for (const [key, label, icon] of [["album-cover-progress", "server.task_covers", "lucide:image-down"], ["artist-image-progress", "server.task_portraits", "lucide:user-round"]] as const) {
            const p = tasks[key];
            if (p && p.current < p.total) list.push({ id: key, label: $t(label), icon, total: p.total, percent: pct(p.current, p.total), detail: p.name, cancel: null });
        }

        // Vérification des artistes multiples (une vérification d'un seul nom ne s'affiche pas)
        if ($artistCheck.running && $artistCheck.total > 1) {
            list.push({ id: "artist-check", label: $t("artist_split.check_now"), icon: "material-symbols:group-search-rounded", total: $artistCheck.total, percent: pct($artistCheck.done, $artistCheck.total), detail: $artistCheck.current || null, cancel: null });
        }

        const batch = tasks["batch-progress"];
        if (batch && tasks["batch-done"]?.job_id !== batch.job_id) {
            list.push({ id: "batch", label: $t("msg.ecriture_des_tags"), icon: "lucide:tags", total: batch.total, percent: pct(batch.done, batch.total), detail: batch.current.split(/[\\/]/).pop() ?? null, cancel: `/api/tags/batch/${batch.job_id}` });
        }
        return list;
    });

    async function cancelTask(task: Task) {
        if (!task.cancel) return;
        await sendOrToast(task.cancel, task.id === "batch" ? "DELETE" : "POST");
        libraryStore.refresh();
    }
</script>

{#if activeTasks.length > 0}
    <div class="flex items-center gap-2.5 min-w-0" transition:slide={{ axis: "x", duration: motion(250) }}>
        <span class="h-3 w-px shrink-0 bg-(--lc-trait)"></span>

        {#each activeTasks as task (task.id)}
            <div
                transition:fade={{ duration: motion(200) }}
                class="group/task min-w-0 flex items-center gap-2 pl-2 pr-2.5 py-1 rounded-lg transition-all duration-500
                       bg-emerald-500/8 dark:bg-emerald-400/8 ring-1 ring-emerald-500/15 dark:ring-emerald-400/10"
                title={task.detail ?? task.label}
            >
                <div class="relative shrink-0 flex items-center justify-center w-4 h-4">
                    <div class="absolute inset-0 rounded-full bg-emerald-500/15 dark:bg-emerald-400/15 animate-ping motion-reduce:animate-none" style="animation-duration: 2s;"></div>
                    <Icon icon={task.icon} width={12} class="relative text-emerald-600 dark:text-emerald-400" />
                </div>

                <div class="min-w-0 flex items-center gap-1.5">
                    <span class="min-w-0 truncate text-[10px] font-medium whitespace-nowrap text-emerald-700 dark:text-emerald-300">{task.label}</span>

                    {#if task.total > 0}
                        <span class="shrink-0 text-[10px] font-semibold tabular-nums text-emerald-600/80 dark:text-emerald-400/70">{task.percent}%</span>
                        <div class="shrink-0 w-16 h-1.5 rounded-full bg-(--lc-rail) overflow-hidden max-[1250px]:hidden">
                            <div class="h-full rounded-full relative overflow-hidden transition-all duration-500 ease-out bg-linear-to-r from-emerald-500 to-emerald-400 dark:from-emerald-400 dark:to-emerald-300"
                                 style="width: {task.percent}%">
                                <div class="lc-reflet absolute inset-0 bg-linear-to-r from-transparent via-white/30 to-transparent"></div>
                            </div>
                        </div>
                        {#if task.detail}
                            <span class="min-w-0 shrink-[999] text-[9px] text-(--lc-mu) truncate max-w-24 max-[1250px]:hidden">{task.detail}</span>
                        {/if}
                    {/if}
                </div>

                {#if task.cancel}
                    <button
                        type="button"
                        onclick={() => cancelTask(task)}
                        class="shrink-0 opacity-0 group-hover/task:opacity-100 focus-visible:opacity-100 transition-opacity duration-200 cursor-pointer
                               p-0.5 rounded hover:bg-red-500/15 text-(--lc-mu) hover:text-red-500 dark:hover:text-red-400"
                        title={$t("batch.cancel")}
                        aria-label={$t("batch.cancel")}
                    >
                        <Icon icon="lucide:x" width={10} />
                    </button>
                {/if}
            </div>
        {/each}
    </div>
{/if}
