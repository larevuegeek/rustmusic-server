<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import { untrack } from "svelte";

    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";

    import { apiFetch } from "$lib/api/http";
    import { localizeErrors } from "$lib/api/json";
    import type { HttpResponse } from "$lib/types/common/http-response";
    import type { MailSettingsData } from "$lib/types/response/admin";
    import type { MailSettingsForm } from "$lib/types/request/admin";

    let { data } = $props();

    // Le formulaire part des réglages enregistrés ; le mot de passe n'est
    // jamais renvoyé par le serveur : champ vide = on garde l'actuel.
    const initial: MailSettingsData = untrack(() => data.settings);

    let form = $state<MailSettingsForm>({
        smtp_host: initial.smtp_host,
        smtp_port: initial.smtp_port,
        smtp_user: initial.smtp_user,
        smtp_password: "",
        from: initial.from,
        public_url: initial.public_url,
    });

    let hasPassword = $state(initial.has_password);
    let port = $state(String(initial.smtp_port));

    let errors = $state<Record<string, string>>({});
    let saving = $state(false);
    let testing = $state(false);
    let notice = $state<string | null>(null);
    let serverError = $state<string | null>(null);

    async function handleSave(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        notice = null;
        serverError = null;
        saving = true;

        try {
            const res = await apiFetch("/api/admin/settings/mail", {
                method: "PUT",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ ...form, smtp_port: Number(port) || 0 }),
            });

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<MailSettingsData> = localizeErrors(await res.json());

            if (!result.valid || !result.data) {
                errors = result.errors;
                return;
            }

            hasPassword = result.data.has_password;
            form.smtp_password = "";
            notice = $t("msg.reglages_enregistres");
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            saving = false;
        }
    }

    async function handleTest() {
        errors = {};
        notice = null;
        serverError = null;
        testing = true;

        try {
            const res = await apiFetch("/api/admin/settings/mail/test", { method: "POST" });

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<string> = localizeErrors(await res.json());

            if (!result.valid) {
                errors = result.errors;
                return;
            }

            notice = $t("msg.email_de_test_envoye_a_p0", { p0: result.data ?? "" });
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            testing = false;
        }
    }
</script>

<OptionGroup foldKey="server.mail" title={$t("ui.envoi_d_emails")} hint={$t("ui.le_serveur_smtp_qu_utilise_rustmusic_pou")}>
    <OptionBlock keywords="smtp email serveur port expéditeur adresse publique" class="p-5">
        <form class="flex flex-col gap-4" onsubmit={handleSave} novalidate>
            <div class="grid grid-cols-[1fr_8rem] max-sm:grid-cols-1 gap-4">
                <SettingsField label={$t("ui.serveur_smtp")} name="smtp_host" placeholder={$t("ui.ex_smtp_exemple_com")} required
                               bind:value={form.smtp_host} error={errors.smtp_host} />
                <SettingsField label="Port" name="smtp_port" inputmode="numeric" placeholder="587" hint="587 / 465" required
                               bind:value={port} error={errors.smtp_port} mono />
            </div>
            <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                <SettingsField label={$t("servers.username")} name="smtp_user" bind:value={form.smtp_user} error={errors.smtp_user} />
                <SettingsField label={$t("servers.password")} name="smtp_password" type="password" autocomplete="new-password"
                               placeholder={hasPassword ? $t("msg.inchange") : ""}
                               hint={hasPassword ? $t("msg.laissez_vide_pour_garder_le_mot_de_passe") : null}
                               bind:value={form.smtp_password} error={errors.smtp_password} />
            </div>
            <SettingsField label={$t("ui.adresse_d_expedition")} name="from" placeholder={$t("ui.ex_rustmusic_musique_exemple_com")} required
                           bind:value={form.from} error={errors.from} />
            <SettingsField label={$t("ui.adresse_publique_du_serveur")} name="public_url" placeholder={$t("ui.ex_https_musique_exemple_com")}
                           hint={$t("msg.l_adresse_a_laquelle_vos_utilisateurs_ou")} bind:value={form.public_url} error={errors.public_url} />

            <SettingsNotice error={errors.smtp ?? serverError} success={notice} />

            <div class="flex items-center justify-between gap-3 flex-wrap">
                <GhostButton icon="material-symbols:send-outline-rounded" label={$t("ui.envoyer_un_email_de_test")} busy={testing} onclick={handleTest} />
                <SettingsButton type="submit" label={$t("ui.enregistrer")} icon="material-symbols:check-rounded" busy={saving} />
            </div>
        </form>
    </OptionBlock>
</OptionGroup>
