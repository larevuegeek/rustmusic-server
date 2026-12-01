<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { goto } from "$app/navigation";

    import Input from "$lib/components/ui/input/Input.svelte";
    import Button from "$lib/components/ui/button/Button.svelte";
    import CardTitle from "$lib/components/install/CardTitle.svelte";

    import { apiFetch } from "$lib/api/http";
    import { localizeErrors, sendJson } from "$lib/api/json";
    import type { LoginData as LoginResult } from "$lib/types/response/account";
    import type { HttpResponse } from "$lib/types/common/http-response";
    import type { LoginData } from "$lib/types/request/auth";

    let form = $state<LoginData>({ login: "", password: "" });

    // Même forme que le backend : { champ: message }. `credentials` porte
    // l'échec global (identifiants faux, compte verrouillé ou désactivé).
    let errors = $state<Record<string, string>>({});

    let submitting = $state(false);

    // ─── Double authentification ───
    // Après un mot de passe valide, le serveur rend un défi : le code de
    // l'application d'authentification (ou un code de secours) le complète.
    let challenge = $state<string | null>(null);
    let code = $state("");

    async function handleCode(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        serverError = null;
        submitting = true;

        const { result, error } = await sendJson<LoginResult>("/api/auth/2fa/verify", "POST", { challenge, code });
        submitting = false;

        if (error || !result) {
            serverError = error;
            return;
        }

        if (!result.valid) {
            errors = result.errors;
            code = "";
            return;
        }

        await goto("/account", { invalidateAll: true });
    }
    let serverError = $state<string | null>(null);

    async function handleSubmit(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        serverError = null;

        if (!form.login.trim()) {
            errors.login = $t("server.auth_login_required");
        }

        if (!form.password) {
            errors.password = $t("server.auth_password_required");
        }

        if (Object.keys(errors).length > 0) {
            return;
        }

        submitting = true;

        try {
            const res = await apiFetch("/api/auth/login", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify(form),
            });

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<LoginResult> = localizeErrors(await res.json());

            if (!result.valid) {
                errors = result.errors;
                // Le mot de passe saisi n'est plus utile après un échec
                form.password = "";
                return;
            }

            // Double authentification : le code de l'application est attendu
            if (result.data?.two_factor && result.data.challenge) {
                challenge = result.data.challenge;
                form.password = "";
                return;
            }

            // La session est posée en cookie HttpOnly par le serveur :
            // invalidateAll pour que /account recharge le compte connecté
            await goto("/account", { invalidateAll: true });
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
        {#if challenge}
        <form class="flex flex-col" onsubmit={handleCode} novalidate>
            <CardTitle
                title={$t("ui.double_authentification")}
                description={$t("ui.saisissez_le_code_a_6_chiffres_de_votre")}
            />

            <Input
                label={$t("ui.code")}
                name="code"
                icon="lucide:shield-check"
                autocomplete="one-time-code"
                inputmode="numeric"
                required
                bind:value={code}
                error={errors.code}
            />

            {#if serverError}
                <p class="mt-4 text-xs text-red-500">{serverError}</p>
            {/if}

            <Button type="submit" label={$t("amp_remote.ok")} icon="lucide:check" size="lg" block loading={submitting} class="mt-8" />

            <button
                type="button"
                class="mt-4 self-center text-xs text-neutral-500 hover:text-neutral-700 dark:hover:text-neutral-300 cursor-pointer"
                onclick={() => { challenge = null; errors = {}; }}
            >
                {$t("profil.back")}
            </button>
        </form>
        {:else}
        <form class="flex flex-col" onsubmit={handleSubmit} novalidate>

            <CardTitle
                title={$t("ui.connexion")}
                description={$t("ui.connectez_vous_pour_retrouver_votre_bibl")}
            />

            {#if errors.credentials}
                <div
                    class="mb-5 flex items-start gap-2
                           px-3.5 py-3 rounded-xl
                           border border-red-500/20
                           bg-red-500/10
                           text-xs text-red-600 dark:text-red-400"
                    role="alert"
                >
                    <Icon icon="heroicons:exclamation-circle" class="w-4 h-4 shrink-0" />
                    {errors.credentials}
                </div>
            {/if}

            <div class="flex flex-col gap-5">
                <Input
                    label={$t("ui.nom_d_utilisateur_ou_email")}
                    name="login"
                    icon="lucide:user"
                    autocomplete="username"
                    required
                    bind:value={form.login}
                    error={errors.login}
                />

                <Input
                    label={$t("servers.password")}
                    name="password"
                    type="password"
                    icon="lucide:lock"
                    autocomplete="current-password"
                    required
                    bind:value={form.password}
                    error={errors.password}
                />
            </div>

            <a
                href="/auth/forgot"
                class="mt-3 self-end text-xs font-medium
                       text-emerald-600 dark:text-emerald-400
                       hover:underline"
            >
                {$t("ui.mot_de_passe_oublie_2")}
            </a>

            {#if serverError}
                <p class="mt-4 flex items-center gap-1.5 text-xs text-red-500">
                    <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                    {serverError}
                </p>
            {/if}

            <Button
                type="submit"
                label={$t("servers.connect")}
                icon="lucide:log-in"
                size="lg"
                block
                loading={submitting}
                class="mt-8"
            />
        </form>
        {/if}
    </div>
</div>
