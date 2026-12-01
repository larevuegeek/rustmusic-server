<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import { untrack } from "svelte";
    import { invalidateAll } from "$app/navigation";

    import Icon from "@iconify/svelte";
    import PasswordStrength from "$lib/components/ui/input/PasswordStrength.svelte";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import TwoFactorSection from "$lib/components/settings/TwoFactorSection.svelte";
    import { sendJson } from "$lib/api/json";

    let { data } = $props();

    const user = $derived(data.me.user);
    const mustChange = $derived(user.must_change_password);

    // ─── Identité ───
    let identity = $state(untrack(() => ({
        display_name: data.me.user.display_name ?? "",
        email: data.me.user.email,
    })));
    let identityErrors = $state<Record<string, string>>({});
    let identityNotice = $state<{ error: string | null; success: string | null }>({ error: null, success: null });
    let savingIdentity = $state(false);

    async function saveIdentity(event: SubmitEvent) {
        event.preventDefault();
        identityErrors = {};
        savingIdentity = true;

        const { result, error } = await sendJson<boolean>("/api/account/me", "PUT", identity);
        savingIdentity = false;

        if (error || !result) {
            identityNotice = { error, success: null };
            return;
        }

        if (!result.valid) {
            identityErrors = result.errors;
            identityNotice = { error: null, success: null };
            return;
        }

        identityNotice = { error: null, success: $t("msg.compte_enregistre") };
        await invalidateAll();
    }

    // ─── Mot de passe ───
    let passwords = $state({ current_password: "", password: "", password_confirm: "" });
    let passwordErrors = $state<Record<string, string>>({});
    let passwordNotice = $state<{ error: string | null; success: string | null }>({ error: null, success: null });
    let savingPassword = $state(false);

    async function savePassword(event: SubmitEvent) {
        event.preventDefault();
        passwordErrors = {};

        if (passwords.password !== passwords.password_confirm) {
            passwordErrors.password_confirm = $t("server.settings_password_mismatch");
            return;
        }

        savingPassword = true;

        const { result, error } = await sendJson<boolean>("/api/auth/password", "PUT", {
            current_password: passwords.current_password,
            password: passwords.password,
        });
        savingPassword = false;

        if (error || !result) {
            passwordNotice = { error, success: null };
            return;
        }

        if (!result.valid) {
            passwordErrors = result.errors;
            passwordNotice = { error: null, success: null };
            return;
        }

        passwords = { current_password: "", password: "", password_confirm: "" };
        passwordNotice = { error: null, success: $t("msg.mot_de_passe_change_vos_autres_appareils") };

        // Un mot de passe provisoire vient d'être remplacé : l'accès se libère
        await invalidateAll();
    }
</script>

{#if mustChange}
    <div class="flex gap-2.5 px-3.5 py-3 rounded-[10px] border text-[13px] leading-normal bg-(--rg-ambg) border-(--rg-ambd) text-(--rg-amtx)" role="alert">
        <Icon icon="material-symbols:warning-outline-rounded" width="18" class="shrink-0 text-(--rg-am)" />
        <span>{$t("ui.votre_mot_de_passe_est_provisoire_choisi")}</span>
    </div>
{/if}

{#if !mustChange}
    <OptionGroup foldKey="server.account_identity" title={$t("ui.mon_compte")} hint={$t("ui.votre_identite_sur_ce_serveur")}>
        <OptionBlock keywords="{$t('ui.nom_d_utilisateur')} {$t('ui.nom_affiche')} {$t('ui.email')} identité" class="p-5">
            <form class="flex flex-col gap-4" onsubmit={saveIdentity} novalidate>
                <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                    <SettingsField label={$t("ui.nom_d_utilisateur")} name="username" value={user.username} disabled />
                    <SettingsField label={$t("ui.nom_affiche")} name="display_name" placeholder={user.username}
                                   bind:value={identity.display_name} error={identityErrors.display_name} />
                </div>
                <SettingsField label={$t("ui.email")} name="email" type="email" autocomplete="email" required
                               bind:value={identity.email} error={identityErrors.email} />
                <div class="flex items-center justify-between gap-3 flex-wrap">
                    <SettingsNotice error={identityNotice.error} success={identityNotice.success} />
                    <span class="ml-auto"><SettingsButton type="submit" label={$t("ui.enregistrer")} icon="material-symbols:check-rounded" busy={savingIdentity} /></span>
                </div>
            </form>
        </OptionBlock>
    </OptionGroup>
{/if}

<OptionGroup foldKey="server.account_password" title={$t("servers.password")} hint={$t("ui.changer_de_mot_de_passe_deconnecte_vos_a")}>
    <OptionBlock keywords="{$t('servers.password')} {$t('ui.nouveau_mot_de_passe')} password" class="p-5">
        <form class="flex flex-col gap-4" onsubmit={savePassword} novalidate>
            <SettingsField label={$t("ui.mot_de_passe_actuel")} name="current_password" type="password" autocomplete="current-password" required
                           bind:value={passwords.current_password} error={passwordErrors.current_password} />
            <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                <div class="flex flex-col gap-2">
                    <SettingsField label={$t("ui.nouveau_mot_de_passe")} name="password" type="password" autocomplete="new-password" required
                                   bind:value={passwords.password} error={passwordErrors.password} />
                    <PasswordStrength password={passwords.password} />
                </div>
                <SettingsField label={$t("ui.confirmation")} name="password_confirm" type="password" autocomplete="new-password" required
                               bind:value={passwords.password_confirm} error={passwordErrors.password_confirm} />
            </div>
            <div class="flex items-center justify-between gap-3 flex-wrap">
                <SettingsNotice error={passwordNotice.error} success={passwordNotice.success} />
                <span class="ml-auto"><SettingsButton type="submit" label={$t("ui.changer_le_mot_de_passe")} icon="material-symbols:check-rounded" busy={savingPassword} /></span>
            </div>
        </form>
    </OptionBlock>
</OptionGroup>

{#if !mustChange}
    <TwoFactorSection />
{/if}
