<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import { onMount } from "svelte";

    import Icon from "@iconify/svelte";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { sendJson } from "$lib/api/json";
    import type { TwoFactorSetupData, TwoFactorStatusData } from "$lib/types/response/account";

    let status = $state<TwoFactorStatusData | null>(null);
    let setup = $state<TwoFactorSetupData | null>(null);
    let recoveryCodes = $state<string[] | null>(null);

    let code = $state("");
    let password = $state("");
    let errors = $state<Record<string, string>>({});
    let notice = $state<string | null>(null);
    let busy = $state(false);

    async function refresh() {
        const { result } = await sendJson<TwoFactorStatusData>("/api/auth/2fa");
        status = result?.data ?? null;
    }

    onMount(refresh);

    async function start() {
        errors = {};
        notice = null;
        busy = true;

        const { result, error } = await sendJson<TwoFactorSetupData>("/api/auth/2fa/setup", "POST");
        busy = false;

        setup = result?.data ?? null;
        notice = error;
    }

    async function enable(event: SubmitEvent) {
        event.preventDefault();
        errors = {};
        busy = true;

        const { result, error } = await sendJson<string[]>("/api/auth/2fa/enable", "POST", { code });
        busy = false;

        if (error || !result) {
            notice = error;
            return;
        }

        if (!result.valid) {
            errors = result.errors;
            return;
        }

        recoveryCodes = result.data;
        setup = null;
        code = "";
        await refresh();
    }

    async function disable(event: SubmitEvent) {
        event.preventDefault();
        errors = {};
        busy = true;

        const { result, error } = await sendJson<boolean>("/api/auth/2fa/disable", "POST", { password });
        busy = false;

        if (error || !result) {
            notice = error;
            return;
        }

        if (!result.valid) {
            errors = result.errors;
            return;
        }

        password = "";
        recoveryCodes = null;
        await refresh();
    }
</script>

<OptionGroup foldKey="server.account_2fa" title={$t("ui.double_authentification")} hint={$t("ui.en_plus_du_mot_de_passe_un_code_a_6_chif")}>
    {#if recoveryCodes}
        <OptionBlock keywords="codes secours" class="px-5 py-4">
            <div class="p-4 rounded-[10px] border bg-(--rg-ambg) border-(--rg-ambd)">
                <p class="text-[13px] font-semibold text-(--rg-amtx) mb-3">{$t("ui.codes_de_secours_notez_les_maintenant_il")}</p>
                <ul class="grid grid-cols-2 gap-1.5 font-mono text-sm text-(--rg-tx)">
                    {#each recoveryCodes as recovery (recovery)}<li>{recovery}</li>{/each}
                </ul>
            </div>
        </OptionBlock>
    {/if}

    {#if status?.enabled}
        <OptionBlock keywords="double authentification 2fa désactiver" class="p-5">
            <p class="flex items-center gap-2 text-[15px] font-semibold text-(--rg-gtx) mb-4">
                <Icon icon="material-symbols:verified-user-outline-rounded" width="20" />
                {$t("server.settings_2fa_on", { n: status.recovery_codes_left })}
            </p>
            <form class="flex flex-wrap items-end gap-3" onsubmit={disable} novalidate>
                <div class="flex-1 min-w-56">
                    <SettingsField label={$t("ui.mot_de_passe_pour_desactiver")} name="tf_password" type="password" autocomplete="current-password"
                                   bind:value={password} error={errors.password} />
                </div>
                <SettingsButton type="submit" label={$t("ui.desactiver")} icon="material-symbols:remove-moderator-outline-rounded" danger busy={busy} />
            </form>
        </OptionBlock>
    {:else if setup}
        <OptionBlock keywords="double authentification 2fa qr" class="p-5">
            <form class="flex flex-col gap-5" onsubmit={enable} novalidate>
                <div class="flex flex-col sm:flex-row gap-5 items-center">
                    <div class="w-48 h-48 shrink-0 rounded-xl overflow-hidden bg-white p-2 [&>svg]:w-full [&>svg]:h-full">
                        <!-- SVG produit par le serveur (crate qrcode), sans contenu utilisateur -->
                        {@html setup.qr_svg}
                    </div>
                    <div class="text-[13px] text-(--rg-mu) flex flex-col gap-2">
                        <p>{$t("ui.scannez_ce_qr_code_avec_votre_applicatio")}</p>
                        <code class="px-2 py-1 rounded-lg bg-(--rg-s2) text-(--rg-tx) font-mono text-xs break-all select-all">{setup.secret}</code>
                    </div>
                </div>
                <SettingsField label={$t("ui.code_affiche_par_l_application")} name="tf_code" autocomplete="one-time-code" inputmode="numeric"
                               bind:value={code} error={errors.code} />
                <div class="flex justify-end gap-2">
                    <GhostButton label={$t("batch.cancel")} onclick={() => (setup = null)} />
                    <SettingsButton type="submit" label={$t("settings.enable")} icon="material-symbols:verified-user-outline-rounded" busy={busy} />
                </div>
            </form>
        </OptionBlock>
    {:else}
        <OptionItem title={$t("ui.activer_la_double_authentification")} desc={$t("server.settings_2fa_off")} keywords="double authentification 2fa totp">
            <SettingsButton label={$t("settings.enable")} icon="material-symbols:add-moderator-outline-rounded" busy={busy} onclick={start} />
        </OptionItem>
    {/if}

    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>
