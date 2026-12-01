<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import { parseServerDate } from "$lib/utils/date";
    import { onMount } from "svelte";

    import Button from "$lib/components/ui/button/Button.svelte";
    import { sendJson } from "$lib/api/json";
    import type { JournalEntry, MoveOutcome } from "$lib/types/response/tags";

    // Les derniers lots (renommages, réécritures de tags), annulables.
    let { ondone }: { ondone: () => void } = $props();

    const KINDS: Record<string, string> = { rename: $t("msg.renommage"), restructure: $t("msg.rangement"), tags: $t("msg.tags") };

    let entries = $state<JournalEntry[]>([]);
    let busy = $state<string | null>(null);
    let message = $state<string | null>(null);

    async function load() {
        const { result } = await sendJson<JournalEntry[]>("/api/tags/journal?limit=20");
        entries = result?.data ?? [];
    }

    async function undo(entry: JournalEntry) {
        busy = entry.id;
        const { result, error } = await sendJson<MoveOutcome>(`/api/tags/journal/${entry.id}/undo`, "POST");
        busy = null;
        message = error ?? (result?.data ? $t("msg.p0_fichier_s_restaure_s", { p0: result.data.succeeded }) : $t("msg.annulation_impossible"));
        await load();
        ondone();
    }

    onMount(load);
</script>

<section class="flex flex-col gap-2 p-4 rounded-xl border border-neutral-200/60 dark:border-neutral-800/60 text-xs">
    {#if message}<p class="text-emerald-600">{message}</p>{/if}
    {#each entries as entry (entry.id)}
        <div class="flex items-center gap-3 py-1.5 border-t first:border-t-0 border-neutral-200/60 dark:border-neutral-800/60">
            <span class="w-20 font-medium">{KINDS[entry.kind] ?? entry.kind}</span>
            <span class="w-36 text-neutral-500 tabular-nums">{parseServerDate(entry.created_at)?.toLocaleString() ?? entry.created_at}</span>
            <span class="flex-1 truncate font-mono text-neutral-500">{entry.pattern ?? ""}</span>
            <span class="tabular-nums">{entry.succeeded}/{entry.total}</span>
            {#if entry.undone_at}
                <span class="w-24 text-right text-neutral-400">{$t("history.already_undone")}</span>
            {:else}
                <Button label={$t("batch.cancel")} variant="ghost" size="sm" loading={busy === entry.id} onclick={() => undo(entry)} />
            {/if}
        </div>
    {:else}
        <p class="text-neutral-500">{$t("ui.aucun_lot_pour_l_instant")}</p>
    {/each}
</section>
