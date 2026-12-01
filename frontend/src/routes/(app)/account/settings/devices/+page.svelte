<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { goto, invalidateAll } from "$app/navigation";

    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import Badge from "$lib/components/ui/text/Badge.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { sendJson } from "$lib/api/json";
    import { formatDateTime } from "$lib/utils/date";
    import type { LoginHistoryData, SessionData } from "$lib/types/response/account";

    let { data } = $props();

    let revoking = $state<string | null>(null);
    let notice = $state<string | null>(null);

    function deviceIcon(session: SessionData): string {
        if (session.device_type === "mobile") return "material-symbols:smartphone-outline";
        if (session.device_type === "bot") return "material-symbols:smart-toy-outline-rounded";
        return "material-symbols:computer-outline-rounded";
    }

    const statusLabels: Record<LoginHistoryData["status"], { label: string; css: string }> = {
        success: { label: $t("msg.reussie"), css: "bg-(--rg-gbg) text-(--rg-gtx) border-(--rg-gbd)" },
        failed: { label: $t("msg.echouee"), css: "bg-red-500/10 text-red-600 dark:text-red-400 border-red-500/30" },
        blocked: { label: $t("msg.bloquee"), css: "bg-(--rg-ambg) text-(--rg-am) border-(--rg-ambd)" },
    };

    const reasonLabels: Record<string, string> = {
        unknown_user: $t("msg.identifiant_inconnu"),
        bad_password: $t("msg.mauvais_mot_de_passe"),
        locked: $t("msg.compte_verrouille"),
        disabled: $t("msg.compte_desactive"),
    };

    async function revoke(session: SessionData) {
        notice = null;
        revoking = session.id;

        const { result, error } = await sendJson<boolean>(`/api/auth/sessions/${session.id}`, "DELETE");
        revoking = null;

        if (error || !result?.valid) {
            notice = error ?? $t("msg.cette_session_n_a_pas_pu_etre_revoquee");
            return;
        }

        // Révoquer son propre appareil, c'est se déconnecter
        if (session.current) {
            await goto("/auth/login", { invalidateAll: true });
            return;
        }

        await invalidateAll();
    }
</script>

<!-- ─── Appareils connectés ─── -->
<OptionGroup foldKey="server.devices_sessions" title={$t("ui.appareils_connectes")} hint={$t("ui.les_navigateurs_et_applications_connecte")}>
    {#each data.sessions as session (session.id)}
        <OptionItem
            title={session.client_name ?? $t("msg.appareil_inconnu")}
            desc={$t("server.settings_session_meta", { ip: session.ip_address ?? "—", date: formatDateTime(session.last_used_at ?? session.created_at) })}
            keywords="session appareil {session.browser ?? ''} {session.os ?? ''}"
        >
            {#snippet lead()}
                <span class="w-10 h-10 shrink-0 rounded-xl flex items-center justify-center {session.current ? 'bg-(--rg-gbg) text-(--rg-gtx)' : 'bg-(--rg-s2) text-(--rg-mu)'}">
                    <Icon icon={deviceIcon(session)} width="20" />
                </span>
            {/snippet}
            {#if session.current}<Badge tone="green">{$t("ui.cet_appareil")}</Badge>{/if}
            <GhostButton
                icon="material-symbols:logout-rounded"
                label={session.current ? $t("msg.se_deconnecter") : $t("msg.revoquer")}
                danger
                busy={revoking === session.id}
                onclick={() => revoke(session)}
            />
        </OptionItem>
    {:else}
        <OptionBlock keywords="" class="px-5 py-4 text-[13px] text-(--rg-mu)">{$t("ui.aucune_session_ouverte")}</OptionBlock>
    {/each}
    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>

<!-- ─── Historique des connexions ─── -->
<OptionGroup foldKey="server.devices_history" title={$t("ui.historique_des_connexions")} hint={$t("ui.les_50_dernieres_tentatives_sur_votre_co")}>
    <OptionBlock keywords="historique connexions tentatives" class="overflow-x-auto scrollbar-app">
        <table class="w-full text-left text-[13px]">
            <thead class="text-[11px] font-bold uppercase tracking-[0.08em] text-(--rg-mu2)">
                <tr>
                    <th class="py-3 pl-5 pr-3 font-bold">{$t("ui.date")}</th>
                    <th class="py-3 pr-3 font-bold">{$t("guide.result")}</th>
                    <th class="py-3 pr-3 font-bold">{$t("ui.navigateur")}</th>
                    <th class="py-3 pr-5 font-bold">IP</th>
                </tr>
            </thead>
            <tbody class="text-(--rg-tx2)">
                {#each data.history as entry, index (index)}
                    <tr class="border-t border-(--rg-line)">
                        <td class="py-2.5 pl-5 pr-3 whitespace-nowrap font-mono text-xs tabular-nums">{formatDateTime(entry.created_at)}</td>
                        <td class="py-2.5 pr-3">
                            <span class="px-1.75 py-0.5 rounded-[5px] border text-[11px] font-bold {statusLabels[entry.status]?.css ?? ''}">
                                {statusLabels[entry.status]?.label ?? entry.status}
                            </span>
                            {#if entry.failure_reason}
                                <span class="ml-1 text-(--rg-mu)">({reasonLabels[entry.failure_reason] ?? entry.failure_reason})</span>
                            {/if}
                        </td>
                        <td class="py-2.5 pr-3">{[entry.browser, entry.os].filter(Boolean).join(" · ") || "—"}</td>
                        <td class="py-2.5 pr-5 font-mono text-xs tabular-nums">{entry.ip_address ?? "—"}</td>
                    </tr>
                {:else}
                    <tr><td colspan="4" class="py-4 px-5 text-(--rg-mu)">{$t("ui.aucune_connexion_enregistree")}</td></tr>
                {/each}
            </tbody>
        </table>
    </OptionBlock>
</OptionGroup>
