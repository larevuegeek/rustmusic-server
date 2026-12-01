<script lang="ts">
    // Sauvegardes de la base (comptes, bibliothèques, playlists…) : faites à la demande ou
    // chaque jour par le serveur, téléchargeables, restaurées au prochain démarrage.
    // L'export / import des réglages et playlists (fichier JSON) est dans « Stockage & données ».
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";

    import { t } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import { formatSize } from "$lib/utils/format";
    import { formatDateTime } from "$lib/utils/date";
    import { popinStore } from "$lib/stores/ui/popin/popin.store";
    import Dialog from "$lib/components/ui/dialog/Dialog.svelte";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import type { Backups } from "./+page";

    let { data } = $props();

    let listing = $state<Backups>(untrack(() => data.listing));
    let busy = $state<string | null>(null);
    let notice = $state<string | null>(null);

    async function run(key: string, url: string, method: "POST" | "DELETE") {
        busy = key;
        notice = null;
        const { result, error } = await sendJson<Backups>(url, method);
        busy = null;
        if (error || !result?.valid || !result.data) {
            notice = error ?? Object.values(result?.errors ?? {})[0] ?? $t("msg.operation_impossible");
            return;
        }
        listing = result.data;
    }

    function restore(name: string) {
        popinStore.open($t("ui.restaurer"), Dialog, {
            message: $t("msg.restaurer_p0_la_base_actuelle_sera_rempl", { p0: name }),
            confirmText: $t("ui.restaurer"),
            cancelText: $t("common.cancel"),
            variant: "danger",
            onConfirm: () => run(name, `/api/admin/backups/${encodeURIComponent(name)}/restore`, "POST"),
        });
    }

    function remove(name: string) {
        popinStore.open($t("common.delete"), Dialog, {
            message: $t("server.settings_backup_delete_confirm", { name }),
            confirmText: $t("common.delete"),
            cancelText: $t("common.cancel"),
            variant: "danger",
            onConfirm: () => run(`del${name}`, `/api/admin/backups/${encodeURIComponent(name)}`, "DELETE"),
        });
    }

    const iconBtn = "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)";
</script>

<OptionGroup foldKey="server.backups" title={$t("ui.sauvegardes")} hint={$t("ui.copies_de_la_base_comptes_bibliotheques")}>
    {#snippet action()}
        <SettingsButton icon="material-symbols:backup-outline-rounded" label={$t("ui.sauvegarder_maintenant")} busy={busy === "create"} onclick={() => run("create", "/api/admin/backups", "POST")} />
    {/snippet}

    {#if listing.pending_restore}
        <OptionBlock keywords="restauration" class="flex items-center gap-3 px-5 py-4 bg-(--rg-ambg) text-(--rg-amtx) text-[13px]">
            <Icon icon="material-symbols:settings-backup-restore-rounded" width="18" class="shrink-0 text-(--rg-am)" />
            <span class="flex-1">{$t("ui.une_restauration_sera_appliquee_au_proch")}</span>
            <GhostButton label={$t("batch.cancel")} onclick={() => run("cancel", "/api/admin/backups/restore", "DELETE")} />
        </OptionBlock>
    {/if}

    {#each listing.backups as backup (backup.name)}
        <OptionItem title={backup.name} desc="{formatDateTime(backup.created_at)} · {formatSize(backup.size)}" keywords="sauvegarde {backup.name}">
            {#snippet lead()}
                <Icon icon="material-symbols:database-outline" width="20" class="shrink-0 text-(--rg-mu)" />
            {/snippet}
            <a href="/api/admin/backups/{encodeURIComponent(backup.name)}" download class={iconBtn} title={$t("podcasts.download")} aria-label={$t("podcasts.download")}>
                <Icon icon="material-symbols:download-rounded" width="18" />
            </a>
            <button type="button" class={iconBtn} title={$t("ui.restaurer")} aria-label={$t("ui.restaurer")} onclick={() => restore(backup.name)}>
                <Icon icon={busy === backup.name ? "material-symbols:progress-activity" : "material-symbols:settings-backup-restore-rounded"} width="18" class={busy === backup.name ? "animate-spin" : ""} />
            </button>
            <button type="button" class="{iconBtn} hover:text-red-600! dark:hover:text-red-400!" title={$t("common.delete")} aria-label={$t("common.delete")} onclick={() => remove(backup.name)}>
                <Icon icon="material-symbols:delete-outline-rounded" width="18" />
            </button>
        </OptionItem>
    {:else}
        <OptionBlock keywords="" class="px-5 py-4 text-[13px] text-(--rg-mu)">{$t("ui.aucune_sauvegarde_pour_l_instant")}</OptionBlock>
    {/each}

    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>

<OptionGroup>
    <OptionItem title={$t("ui.export_et_import")} desc={$t("ui.reglages_profils_playlists_et_titres_aim")} keywords="export import json">
        <a href="/account/settings/storage" class="shrink-0 h-8 px-3 flex items-center gap-1.5 rounded-lg border border-(--rg-off) hover:border-(--rg-bd2) text-[13px] font-semibold text-(--rg-tx2) hover:text-(--rg-tx)">
            <Icon icon="material-symbols:database-outline-rounded" width="17" />{$t("settings.storage")}
        </a>
    </OptionItem>
</OptionGroup>
