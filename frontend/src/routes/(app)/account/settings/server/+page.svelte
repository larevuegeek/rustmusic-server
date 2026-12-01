<script lang="ts">
    // Serveur : son nom, sa version, les mises à jour publiées et son journal. Sa remise à zéro
    // et l'export des playlists sont dans « Stockage & données », comme les données de la 0.4.
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";

    import { t, lang } from "$lib/i18n/i18n";
    import { sendJson } from "$lib/api/json";
    import { formatSize } from "$lib/utils/format";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import TextField from "$lib/components/ui/input/TextField.svelte";
    import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import Badge from "$lib/components/ui/text/Badge.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";

    let { data } = $props();

    type Update = { current: string; latest: string | null; available: boolean; notes: string | null; url: string | null; published_at: string | null };

    let name = $state(untrack(() => data.server?.name ?? "RustMusic"));
    let erreurNom = $state<string | null>(null);
    let enregistre = $state(false);
    let notice = $state<string | null>(null);

    let update = $state<Update | null>(null);
    let checking = $state(false);

    let logs = $state<string[] | null>(null);
    let level = $state<"all" | "ERROR" | "WARN">("all");
    const shown = $derived((logs ?? []).filter((l) => level === "all" || l.includes(level)));

    async function saveName(value: string) {
        const next = value.trim();
        if (!next || next === name) return;
        erreurNom = null;
        const { result, error } = await sendJson("/api/admin/server", "PUT", { name: next });
        if (error || !result) notice = error;
        else if (!result.valid) erreurNom = Object.values(result.errors)[0] ?? null;
        else {
            name = next;
            enregistre = true;
            setTimeout(() => (enregistre = false), 1500);
        }
    }

    async function checkUpdate() {
        checking = true;
        const { result, error } = await sendJson<Update>("/api/admin/server/update");
        checking = false;
        update = result?.data ?? null;
        notice = error;
    }

    async function loadLogs() {
        const { result } = await sendJson<{ lines: string[] }>("/api/admin/server/logs?lines=1000");
        logs = (result?.data?.lines ?? []).reverse();
    }
</script>

<!-- ─── Identité du serveur ─── -->
<OptionGroup foldKey="server.server_identity" title={$t("servers.dlna_root")} hint={$t("ui.le_nom_affiche_sur_la_page_de_connexion")}>
    <OptionItem title={$t("servers.name")} desc={erreurNom ?? (enregistre ? $t("msg.enregistre") : $t("ui.le_nom_affiche_sur_la_page_de_connexion"))} keywords="nom serveur connexion">
        <TextField value={name} label={$t("servers.name")} maxlength={64} class="w-56 max-sm:w-40" onchange={saveName} />
    </OptionItem>
    {#if data.server}
        <OptionItem title={$t("feedback.diag_version")} keywords="version">
            <Badge tone="green">v{data.server.version}</Badge>
        </OptionItem>
        <OptionItem title={$t("settings.open_data_folder")} value={data.server.data_dir ?? "—"} keywords="dossier données" />
        <OptionItem title={$t("ui.base")} desc={formatSize(data.server.database_size)} keywords="base sqlite taille" />
        <OptionItem title={$t("ui.journal")} value={data.server.log_file} keywords="journal log fichier" />
    {/if}
</OptionGroup>

<!-- ─── Mises à jour ─── -->
<OptionGroup foldKey="server.server_update" title={$t("ui.mises_a_jour")} hint={$t("ui.la_derniere_version_publiee_de_rustmusic")}>
    <OptionItem
        title={$t("settings.update_check")}
        desc={update ? (update.available ? $t("server.settings_update_available", { version: update.latest ?? "" }) : $t("server.settings_update_uptodate", { version: update.current })) : $t("ui.la_derniere_version_publiee_de_rustmusic")}
        keywords="mise à jour version publication"
    >
        <GhostButton icon="material-symbols:sync-rounded" label={$t("settings.update_check")} busy={checking} onclick={checkUpdate} />
    </OptionItem>
    {#if update?.available}
        <OptionBlock keywords="notes version" class="px-5 py-4">
            {#if update.notes}
                <pre class="whitespace-pre-wrap font-sans text-[13px] leading-relaxed text-(--rg-tx2) max-h-72 overflow-y-auto scrollbar-app">{update.notes}</pre>
            {/if}
            {#if update.url}
                <a href={update.url} target="_blank" rel="noopener" class="mt-2 inline-flex items-center gap-1.5 text-[13px] font-semibold text-(--rg-gtx) hover:underline">
                    {$t("ui.voir_la_publication")}<Icon icon="material-symbols:open-in-new-rounded" width="14" />
                </a>
            {/if}
        </OptionBlock>
    {/if}
</OptionGroup>

<!-- ─── Journal : avertissements et erreurs ─── -->
<OptionGroup foldKey="server.server_logs" title={$t("ui.journal")} hint={$t("ui.avertissements_et_erreurs_du_serveur_les")}>
    {#snippet action()}
        <GhostButton icon="material-symbols:article-outline-rounded" label={logs ? $t("msg.actualiser") : $t("msg.afficher")} onclick={loadLogs} />
    {/snippet}
    {#if logs}
        <OptionBlock keywords="journal erreurs avertissements" class="flex flex-col gap-3 p-4">
            <SegmentedControl
                variant="discret"
                class="self-start"
                value={level}
                label={$t("ui.journal")}
                options={[
                    { value: "all", label: $t("server.settings_logs_all") },
                    { value: "ERROR", label: $t("server.settings_logs_errors") },
                    { value: "WARN", label: $t("server.settings_logs_warnings") },
                ]}
                onchange={(v) => (level = v as typeof level)}
            />
            <pre class="text-[11px] leading-relaxed font-mono max-h-96 overflow-auto scrollbar-app p-3 rounded-[10px] bg-(--rg-creux) border border-(--rg-line) text-(--rg-tx2)">{#each shown as line, i (i)}<span class={line.includes("ERROR") ? "text-red-600 dark:text-red-400" : line.includes("WARN") ? "text-(--rg-am)" : ""}>{line}</span>{"\n"}{:else}{$t("server.settings_logs_empty")}{/each}</pre>
            <p class="text-xs text-(--rg-mu)">{$t("server.settings_logs_count", { n: shown.length.toLocaleString($lang) })}</p>
        </OptionBlock>
    {/if}
</OptionGroup>

{#if notice}<SettingsNotice error={notice} />{/if}
