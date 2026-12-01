<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { page } from "$app/state";
    import { goto } from "$app/navigation";

    import Input from "$lib/components/ui/input/Input.svelte";
    import PasswordStrength from "$lib/components/ui/input/PasswordStrength.svelte";
    import Button from "$lib/components/ui/button/Button.svelte";
    import CardTitle from "$lib/components/install/CardTitle.svelte";

    import { apiFetch } from "$lib/api/http";
    import { localizeErrors } from "$lib/api/json";
    import type { HttpResponse } from "$lib/types/common/http-response";

    // Le jeton du lien reçu par email (`/auth/reset?token=…`)
    const token = page.url.searchParams.get("token") ?? "";

    // Lien d'invitation : la personne choisit son premier mot de passe
    const invite = page.url.searchParams.get("invite") === "1";

    let password = $state("");
    let passwordConfirm = $state("");
    let errors = $state<Record<string, string>>({});

    let submitting = $state(false);
    let serverError = $state<string | null>(null);
    let done = $state(false);

    async function handleSubmit(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        serverError = null;

        if (password.length < 8) {
            errors.password = $t("server.auth_password_too_short");
        }

        if (passwordConfirm !== password) {
            errors.password_confirm = $t("server.settings_password_mismatch");
        }

        if (Object.keys(errors).length > 0) {
            return;
        }

        submitting = true;

        try {
            const res = await apiFetch("/api/auth/password/reset", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ token, password }),
            });

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<boolean> = localizeErrors(await res.json());

            if (!result.valid) {
                errors = result.errors;
                return;
            }

            done = true;
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            submitting = false;
        }
    }
</script>

<div class="relative flex-1 flex items-center justify-center px-4 md:px-10 pb-8 min-h-0">
    <div
        class="w-full max-w-md
               rounded-2xl
               px-6 md:px-10 py-8 md:py-10
               bg-white/70 dark:bg-neutral-900/60
               backdrop-blur-xl
               border
               border-neutral-200/60
               dark:border-neutral-800/60
               shadow-2xl shadow-emerald-500/5"
    >
        {#if done}
            <CardTitle
                title={invite ? $t("msg.compte_pret") : $t("msg.mot_de_passe_modifie")}
                description={invite
                    ? $t("msg.votre_mot_de_passe_est_enregistre_vous_p")
                    : $t("msg.votre_nouveau_mot_de_passe_est_enregistr")}
            />

            <Button label={$t("servers.connect")} icon="lucide:log-in" size="lg" block onclick={() => goto("/auth/login")} />
        {:else if !token || errors.token}
            <CardTitle
                title={$t("ui.lien_invalide")}
                description={errors.token ?? $t("msg.ce_lien_de_reinitialisation_est_incomple")}
            />

            <Button label={$t("ui.demander_un_nouveau_lien")} icon="lucide:mail" size="lg" block onclick={() => goto("/auth/forgot")} />
        {:else}
            <form class="flex flex-col" onsubmit={handleSubmit} novalidate>

                <CardTitle
                    title={invite ? $t("msg.bienvenue") : $t("msg.nouveau_mot_de_passe")}
                    description={invite
                        ? $t("msg.un_compte_vous_a_ete_cree_choisissez_vot")
                        : $t("msg.choisissez_le_mot_de_passe_de_votre_comp")}
                />

                <div class="flex flex-col gap-5">
                    <div class="flex flex-col gap-2">
                        <Input
                            label={$t("ui.nouveau_mot_de_passe")}
                            name="password"
                            type="password"
                            icon="lucide:lock"
                            autocomplete="new-password"
                            required
                            bind:value={password}
                            error={errors.password}
                        />

                        <PasswordStrength {password} />
                    </div>

                    <Input
                        label={$t("ui.confirmation")}
                        name="password_confirm"
                        type="password"
                        icon="lucide:lock-keyhole"
                        autocomplete="new-password"
                        required
                        bind:value={passwordConfirm}
                        error={errors.password_confirm}
                    />
                </div>

                {#if serverError}
                    <p class="mt-4 flex items-center gap-1.5 text-xs text-red-500">
                        <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                        {serverError}
                    </p>
                {/if}

                <Button
                    type="submit"
                    label={$t("ui.enregistrer")}
                    icon="lucide:check"
                    size="lg"
                    block
                    loading={submitting}
                    class="mt-8"
                />
            </form>
        {/if}
    </div>
</div>
