<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import PasswordStrength from "$lib/components/ui/input/PasswordStrength.svelte";
    import Icon from "@iconify/svelte";
    import { fly } from "svelte/transition";

    import { page } from "$app/state";
    import { goto } from "$app/navigation";

    import { apiFetch } from "$lib/api/http";
    import { localizeErrors } from "$lib/api/json";
    import type { HttpResponse } from "$lib/types/common/http-response";
    import type { AdminData, LibraryData } from "$lib/types/request/install";
    import InstallFolderExplorer from "$lib/components/install/InstallFolderExplorer.svelte";
    import InstallDisc from "$lib/components/install/InstallDisc.svelte";
    import InstallFeatures from "$lib/components/install/InstallFeatures.svelte";
    import InstallStepper from "$lib/components/install/InstallStepper.svelte";
    import InstallTokenField from "$lib/components/install/InstallTokenField.svelte";
    import InstallField from "$lib/components/install/InstallField.svelte";
    import InstallHeading from "$lib/components/install/InstallHeading.svelte";
    import InstallButton from "$lib/components/install/InstallButton.svelte";

    import { installStore } from "$lib/stores/install/install.store";


    const steps = $derived([
        { label: $t("msg.bienvenue"),      description: $t("msg.presentation_du_serveur") },
        { label: $t("msg.administrateur"), description: $t("msg.creation_du_compte") },
        { label: $t("msg.bibliotheque"),   description: $t("msg.dossiers_musicaux") },
        { label: $t("msg.finalisation"),   description: $t("msg.pret_a_ecouter") },
    ]);

    // L'état du wizard (étape courante, formulaire, token) vit dans
    // installStore, persisté en sessionStorage : un refresh reprend où on
    // en était. Ne restent locaux que les états éphémères (erreurs, envoi).

    // ─── Erreurs de validation ───
    // Map dynamique { champ: message }, la même forme que le backend :
    // une clé absente = pas d'erreur, reset = objet vide.
    let errors = $state<Record<string, string>>({});

    let submitting = $state(false);
    let serverError = $state<string | null>(null);

    // ─── Code d'installation (modèle Jenkins) ───
    // Affiché dans la console du serveur au démarrage, exigé par tous les
    // endpoints du wizard via le header X-Install-Token. Quand le serveur a
    // ouvert le navigateur lui-même (?token=… dans l'URL), le champ de
    // saisie est inutile — il n'apparaît qu'en accès manuel, ou si le code
    // de l'URL s'avère invalide (serveur redémarré entre-temps).
    const tokenFromUrl = page.url.searchParams.get("token");

    //Le token de l'URL écrase celui du store : il vient du serveur (qui a
    //ouvert le navigateur), il est forcément le plus frais
    if (tokenFromUrl) {
        $installStore.token = tokenFromUrl;
    }

    let showTokenField = $state(tokenFromUrl === null && $installStore.token === "");

    async function startInstall() {
        errors = {};
        serverError = null;

        if (!$installStore.token.trim()) {
            errors.install_token = $t("server.install_token_required");
            showTokenField = true;
            return;
        }

        submitting = true;

        try {
            const res = await apiFetch("/api/install/token/verify", {
                headers: { "X-Install-Token": $installStore.token.trim() },
            });

            if (!res.ok) {
                errors.install_token = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const valid: boolean = await res.json();

            if (!valid) {
                errors.install_token = $t("server.install_token_invalid");
                showTokenField = true;
                return;
            }

            $installStore.token = $installStore.token.trim();
            nextStep();
        } catch {
            errors.install_token = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            submitting = false;
        }
    }

    // ─── Validation du step 1 (Administrateur) ───
    async function handleSubmitStep1(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        serverError = null;

        if ($installStore.form.admin.password_confirm !== $installStore.form.admin.password) {
            errors.password_confirm = $t("server.settings_password_mismatch");
            return;
        }

        submitting = true;

        try {
            const res = await apiFetch("/api/install/validate/admin", {
                method: "POST",
                headers: {
                    "Content-Type": "application/json",
                    "X-Install-Token": $installStore.token,
                },
                body: JSON.stringify({
                    server_name: $installStore.form.server.name,
                    username: $installStore.form.admin.username,
                    email: $installStore.form.admin.email,
                    password: $installStore.form.admin.password,
                }),
            });

            if (res.status === 401 || res.status === 403) {
                serverError = $t("server.install_token_invalid_or_done");
                return;
            }

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<AdminData> = localizeErrors(await res.json());

            if (!result.valid) {
                // Les erreurs du serveur ont déjà la bonne forme
                errors = result.errors;
                return;
            }

            // On reprend les valeurs normalisées (trim) renvoyées par le serveur
            if (result.data) {
                $installStore.form.server.name = result.data.server_name;
                $installStore.form.admin.username = result.data.username;
                $installStore.form.admin.email = result.data.email;
            }

            // Étape suivante préremplie (modifiable) : le profil prend le nom du compte,
            // la bibliothèque un nom simple. Ce qui a déjà été saisi est gardé.
            if (!$installStore.form.profil.name.trim()) {
                $installStore.form.profil.name = $installStore.form.admin.username;
            }
            if (!$installStore.form.library.name.trim()) {
                $installStore.form.library.name = $t("msg.ma_musique");
            }

            nextStep();
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            submitting = false;
        }
    }

    // ─── Validation du step 2 (Profil & bibliothèque) ───
    // On mémorise sans rien créer : le serveur valide, tout s'écrit
    // à la finalisation (POST unique /api/install/run).
    async function handleSubmitStep2(event: SubmitEvent) {
        event.preventDefault();

        errors = {};
        serverError = null;

        submitting = true;

        try {
            const res = await apiFetch("/api/install/validate/library", {
                method: "POST",
                headers: {
                    "Content-Type": "application/json",
                    "X-Install-Token": $installStore.token,
                },
                body: JSON.stringify({
                    profil_name: $installStore.form.profil.name,
                    library_name: $installStore.form.library.name,
                    paths: $installStore.form.library.paths,
                }),
            });

            if (res.status === 401 || res.status === 403) {
                serverError = $t("server.install_token_invalid_or_done");
                return;
            }

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<LibraryData> = localizeErrors(await res.json());

            if (!result.valid) {
                errors = result.errors;
                return;
            }

            // On reprend les valeurs normalisées renvoyées par le serveur
            if (result.data) {
                $installStore.form.profil.name = result.data.profil_name;
                $installStore.form.library.name = result.data.library_name;
                $installStore.form.library.paths = result.data.paths;
            }

            nextStep();
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            submitting = false;
        }
    }

    // ─── Finalisation (step 3) ───
    let installing = $state(false);
    let installDone = $state(false);
    // La bibliothèque créée à l'installation (son premier scan est parti) : l'écran de fin le dit
    let installedLibrary = $state<string | null>(null);

    // Fin de l'assistant : l'interface d'abord, la remise à zéro ensuite (sinon l'étape 1
    // réapparaît le temps de la navigation)
    async function openApp() {
        await goto("/account");
        installStore.clear();
    }

    // Récapitulatif affiché avant le grand saut
    const recap = $derived([
        {
            icon: "lucide:server",
            label: $t("msg.serveur"),
            value: $installStore.form.server.name,
            detail: null as string | null,
        },
        {
            icon: "lucide:user-round-cog",
            label: $t("msg.compte_administrateur"),
            value: $installStore.form.admin.username,
            detail: $installStore.form.admin.email,
        },
        {
            icon: "lucide:circle-user-round",
            label: $t("msg.profil_d_ecoute"),
            value: $installStore.form.profil.name || $installStore.form.admin.username,
            detail: $installStore.form.profil.name ? null : $t("msg.reprend_le_nom_du_compte_etape_passee"),
        },
        {
            icon: "lucide:library",
            label: $t("msg.bibliotheque"),
            value: $installStore.form.library.name || "Aucune pour l'instant",
            detail: $installStore.form.library.paths.length > 0
                ? $t("msg.p0_dossier_s_le_scan_demarrera_depuis_le", { p0: $installStore.form.library.paths.length })
                : $t("msg.vous_pourrez_la_creer_plus_tard_dans_les"),
        },
    ]);

    async function handleInstall() {
        errors = {};
        serverError = null;

        installing = true;

        try {
            const res = await apiFetch("/api/install/run", {
                method: "POST",
                headers: {
                    "Content-Type": "application/json",
                    "X-Install-Token": $installStore.token,
                },
                body: JSON.stringify({
                    server_name: $installStore.form.server.name,
                    username: $installStore.form.admin.username,
                    email: $installStore.form.admin.email,
                    password: $installStore.form.admin.password,
                    profil_name: $installStore.form.profil.name,
                    library_name: $installStore.form.library.name,
                    paths: $installStore.form.library.paths,
                }),
            });

            if (res.status === 401 || res.status === 403) {
                serverError = $t("server.install_token_invalid_or_done");
                return;
            }

            if (!res.ok) {
                serverError = $t("msg.le_serveur_ne_repond_pas_reessayez_dans");
                return;
            }

            const result: HttpResponse<boolean> = localizeErrors(await res.json());

            if (!result.valid) {
                //Les messages s'afficheront sous les champs en revenant en arrière
                errors = result.errors;
                serverError = $t("server.install_final_failed");
                return;
            }

            //La session est posée en cookie par le serveur : on est connecté. L'écran de
            //félicitations reste affiché jusqu'au clic sur « Ouvrir RustMusic »
            installedLibrary = $installStore.form.library.paths.length > 0
                ? $installStore.form.library.name || $t("msg.la_bibliotheque")
                : null;
            installDone = true;
        } catch {
            serverError = $t("msg.impossible_de_contacter_le_serveur");
        } finally {
            installing = false;
        }
    }

    // Passer cette étape : ni profil ni bibliothèque à l'installation,
    // tout reste créable ensuite dans les réglages.
    function skipStep2() {
        $installStore.form.profil.name = "";
        $installStore.form.library.name = "";
        $installStore.form.library.paths = [];

        errors = {};
        serverError = null;

        nextStep();
    }

    // ─── Dossiers de la bibliothèque ───
    function addPath(path: string) {
        if (!$installStore.form.library.paths.includes(path)) {
            //Réassignation (pas de push) : c'est elle qui notifie le store
            //et déclenche la persistance en sessionStorage
            $installStore.form.library.paths = [...$installStore.form.library.paths, path];
        }
    }

    function removePath(path: string) {
        $installStore.form.library.paths = $installStore.form.library.paths.filter((p) => p !== path);
    }

    // ─── Garde-fou de navigation ───
    // Étape la plus avancée déverrouillée. Seul nextStep() la fait
    // progresser — et nextStep() n'est appelé qu'après validation de
    // l'étape courante. Impossible d'atteindre une étape non méritée.
    function nextStep() {
        if ($installStore.currentStep >= steps.length - 1) return;

        $installStore.currentStep = $installStore.currentStep + 1;
        $installStore.maxStepReached = Math.max($installStore.maxStepReached, $installStore.currentStep);
    }

    function prevStep() {
        if ($installStore.currentStep <= 0) return;

        $installStore.currentStep = $installStore.currentStep - 1;
    }

    // Navigation directe via le stepper : uniquement vers une étape
    // déjà déverrouillée — avancer passe forcément par la validation.
    function goTo(step: number) {
        if (step < 0 || step > $installStore.maxStepReached || step === $installStore.currentStep) return;

        $installStore.currentStep = step;
    }
</script>

<div class="relative flex-1 min-h-0 flex items-center justify-center px-4 md:px-10 pb-4">
<div
    role="dialog"
    aria-modal="true"
    aria-labelledby="install-title"
    class="relative isolate w-full max-w-265 p-px rounded-[29px]
           {$installStore.currentStep === 2 ? 'h-full max-h-215 flex flex-col' : 'max-h-full flex flex-col'}
           bg-neutral-200/80 dark:bg-white/8
           shadow-[0_1px_2px_rgba(0,0,0,0.06),0_8px_16px_-6px_rgba(0,0,0,0.08),0_28px_56px_-16px_rgba(0,0,0,0.18),0_60px_120px_-30px_rgba(0,0,0,0.22),0_0_80px_-30px_rgb(0_201_80/0.25)]
           dark:shadow-[0_1px_2px_rgba(0,0,0,0.6),0_10px_20px_-6px_rgba(0,0,0,0.6),0_32px_64px_-16px_rgba(0,0,0,0.85),0_70px_140px_-30px_rgba(0,0,0,0.95),0_0_100px_-30px_rgb(0_201_80/0.3)]"
>
    <!-- Liseré : un trait de lumière sur le bord haut, qui s'éteint vers les côtés -->
    <div
        aria-hidden="true"
        class="absolute top-0 inset-x-[20%] h-px z-10 pointer-events-none
               bg-linear-to-r from-transparent via-green-500/50 dark:via-green-400/60 to-transparent"
    ></div>
    <div
        class="relative h-full min-h-0 flex flex-col overflow-hidden rounded-[28px]
               bg-white dark:bg-linear-to-b dark:from-[#111312] dark:to-[#0A0B0B]
               shadow-[inset_0_1px_0_rgba(255,255,255,0.07)]"
    >
        <!-- Le reflet du liseré, qui descend à peine dans la carte -->
        <div
            aria-hidden="true"
            class="absolute top-0 inset-x-[15%] h-24 pointer-events-none
                   bg-[radial-gradient(50%_100%_at_50%_0%,rgb(0_201_80/0.07),transparent)] dark:bg-[radial-gradient(50%_100%_at_50%_0%,rgb(0_201_80/0.1),transparent)]"
        ></div>
        <!-- Le contenu glisse à chaque changement d'étape -->
        {#key $installStore.currentStep}
        <div class="flex-1 min-h-0 flex flex-col" in:fly={{ y: 12, duration: 300 }}>

        {#if $installStore.currentStep === 0}

            <!-- Centré quand tout tient, sinon on défile depuis le haut -->
            <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app">
            <div class="min-h-full flex">

                <div class="hidden md:block flex-[1_1_300px]">
                    <InstallDisc />
                </div>

                <div class="flex-[1.5_1_480px] min-w-0 flex flex-col justify-center short:gap-3.5 px-5 md:pl-3 md:pr-12 short:pt-5 short:pb-5 {showTokenField ? 'gap-5 pt-10 pb-9' : 'gap-7 pt-14 pb-12'}">

                    <div class="flex flex-wrap items-center gap-3 text-[11px] font-semibold uppercase tracking-[0.16em] text-green-600 dark:text-green-400">
                        <span aria-hidden="true" class="w-7 h-0.5 rounded-sm bg-current"></span>
                        {$t("server.install_kicker")}
                        <span class="normal-case tracking-normal text-xs font-medium rounded-full px-2.5 py-1 border border-neutral-200 dark:border-white/14 text-neutral-600 dark:text-[#D5DBD7]">
                            {$t("server.install_duration", { steps: steps.length })}
                        </span>
                    </div>

                    <h1 id="install-title" class="text-[clamp(32px,3.2vw,46px)] leading-[1.05] font-bold tracking-[-0.045em] text-balance">
                        {$t("ui.bienvenue_sur")}
                        <span class="text-green-500 dark:text-green-400 [text-shadow:0_0_44px_rgb(0_201_80/0.55)]">{$t("app.name")}</span>
                    </h1>

                    <p class="max-w-105 text-[15px] leading-relaxed text-pretty text-neutral-500 dark:text-[#B3BBB6]">
                        {$t("ui.votre_serveur_musical_audiophile_est_pre")}
                    </p>

                    <!-- Code d'installation : masqué quand il arrive par l'URL
                         (navigateur ouvert par le serveur lui-même) -->
                    {#if showTokenField}
                        <InstallTokenField bind:value={$installStore.token} error={errors.install_token} onsubmit={startInstall} />
                    {/if}

                    <div class="flex flex-wrap items-center gap-x-5 gap-y-3.5">
                        <InstallButton
                            label={$t("ui.commencer_l_installation")}
                            icon="lucide:play"
                            loading={submitting}
                            onclick={startInstall}
                        />

                        <!-- Avec le champ du code, son aide suffit : on allège -->
                        {#if !showTokenField}
                            <p class="flex items-center gap-2 text-xs text-neutral-500 dark:text-[#A3ACA7]">
                                <Icon icon="lucide:shield-check" width={15} />
                                {$t("ui.vos_donnees_restent_chez_vous_sur_votre")}
                            </p>
                        {/if}
                    </div>

                    <div class={showTokenField ? "short:hidden" : ""}>
                        <InstallFeatures />
                    </div>
                </div>
            </div>
            </div>

        {/if}

        {#if $installStore.currentStep === 1}

            <!-- Étape Administrateur : le disque à gauche, comme l'accueil -->
            <form class="flex-1 min-h-0 overflow-y-auto scrollbar-app" onsubmit={handleSubmitStep1} novalidate>
            <div class="min-h-full flex">

                <div class="hidden md:block flex-[1_1_280px]">
                    <InstallDisc />
                </div>

                <div class="flex-[2.4_1_520px] min-w-0 flex flex-col justify-center gap-5.5 short:gap-3.5 px-5 md:pl-4 md:pr-12 pt-11 pb-8 short:pt-5 short:pb-5">

                    <InstallHeading
                        step={2}
                        total={steps.length}
                        title={$t("ui.compte_administrateur")}
                        description={$t("ui.ce_compte_aura_tous_les_droits_sur_le_se")}
                    />

                    <div class="flex flex-col gap-4 short:gap-3">
                        <InstallField
                            label={$t("servers.name")}
                            name="server_name"
                            icon="lucide:server"
                            placeholder={$t("ui.ex_rustmusic_du_salon_serveur_hi_fi_nas")}
                            hint={$t("msg.le_nom_affiche_sur_votre_reseau_et_vos_a")}
                            required
                            bind:value={$installStore.form.server.name}
                            error={errors.server_name}
                        />

                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <InstallField
                                label={$t("ui.nom_d_utilisateur")}
                                name="username"
                                icon="lucide:user"
                                placeholder={$t("ui.ex_admin_david_melomane")}
                                hint={$t("msg.lettres_chiffres_tirets_et_underscores")}
                                autocomplete="username"
                                required
                                bind:value={$installStore.form.admin.username}
                                error={errors.username}
                            />

                            <InstallField
                                label={$t("ui.email")}
                                name="email"
                                type="email"
                                icon="lucide:mail"
                                placeholder={$t("ui.ex_prenom_nom_domaine_com")}
                                hint={$t("msg.sert_a_recuperer_votre_compte")}
                                autocomplete="email"
                                required
                                bind:value={$installStore.form.admin.email}
                                error={errors.email}
                            />
                        </div>

                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <InstallField
                                label={$t("servers.password")}
                                name="password"
                                type="password"
                                icon="lucide:lock"
                                placeholder={$t("ui.8_caracteres_minimum")}
                                hint={$t("msg.melangez_majuscules_chiffres_et_caracter")}
                                autocomplete="new-password"
                                required
                                bind:value={$installStore.form.admin.password}
                                error={errors.password}
                            >
                                <PasswordStrength password={$installStore.form.admin.password} />
                            </InstallField>

                            <InstallField
                                label={$t("ui.confirmation")}
                                name="password_confirm"
                                type="password"
                                icon="lucide:lock-keyhole"
                                placeholder={$t("ui.retapez_le_meme_mot_de_passe")}
                                autocomplete="new-password"
                                required
                                bind:value={$installStore.form.admin.password_confirm}
                                error={errors.password_confirm}
                            />
                        </div>
                    </div>

                    <!-- Erreur serveur (réseau, 500…) -->
                    {#if serverError}
                        <p class="flex items-center gap-1.5 text-xs text-red-500 dark:text-red-400">
                            <Icon icon="lucide:circle-alert" width={14} class="shrink-0" />
                            {serverError}
                        </p>
                    {/if}

                    <div class="flex flex-wrap items-center justify-between gap-3 pt-2 short:pt-0">
                        <InstallButton variant="back" label={$t("common.back")} onclick={prevStep} />
                        <InstallButton type="submit" label={$t("common.next")} loading={submitting} />
                    </div>
                </div>
            </div>
            </form>

        {/if}

        {#if $installStore.currentStep === 2}

            <!-- Étape Bibliothèque : l'explorateur prend la hauteur restante -->
            <form class="flex-1 min-h-0 flex" onsubmit={handleSubmitStep2} novalidate>

                <div class="hidden md:block flex-[1_1_280px]">
                    <InstallDisc />
                </div>

                <!-- Grille : en-tête, champs et boutons à leur hauteur, les dossiers prennent le reste (200 px au moins) -->
                <div class="flex-[2.4_1_520px] min-w-0 min-h-0 overflow-y-auto scrollbar-app grid grid-rows-[auto_auto_minmax(12.5rem,1fr)_auto] gap-5 short:gap-3.5 px-5 md:pl-4 md:pr-12 pt-10 pb-7 short:pt-5 short:pb-5">

                    <InstallHeading
                        step={3}
                        total={steps.length}
                        title={$t("ui.profil_et_bibliotheque")}
                        description={$t("ui.creez_votre_profil_d_ecoute_et_indiquez")}
                    />

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
                        <InstallField
                            label={$t("profil.name_label")}
                            name="profil_name"
                            icon="lucide:circle-user-round"
                            placeholder={$t("ui.ex_david_salon_invites")}
                            hint={$t("msg.le_profil_porte_vos_favoris_playlists_et")}
                            required
                            bind:value={$installStore.form.profil.name}
                            error={errors.profil_name}
                        />

                        <InstallField
                            label={$t("popins.library_name")}
                            name="library_name"
                            icon="lucide:library"
                            placeholder={$t("ui.ex_ma_musique_vinyles_rippes_jazz")}
                            required
                            bind:value={$installStore.form.library.name}
                            error={errors.library_name}
                        />
                    </div>

                    <!-- Dossiers musicaux -->
                    <div class="min-h-0 flex flex-col gap-2">
                        <span id="install_folders_label" class="text-xs font-medium text-neutral-600 dark:text-[#D5DBD7]">
                            {$t("ui.dossiers_musicaux")} <span aria-hidden="true" class="text-green-500">*</span>
                        </span>

                        <InstallFolderExplorer onadd={addPath} token={$installStore.token} error={errors.paths} />

                        {#if errors.paths}
                            <p class="flex items-center gap-1.5 text-xs text-red-500 dark:text-red-400">
                                <Icon icon="lucide:circle-alert" width={13} class="shrink-0" />
                                {errors.paths}
                            </p>
                        {/if}

                        <!-- Dossiers retenus -->
                        {#if $installStore.form.library.paths.length > 0}
                            <ul class="flex flex-wrap gap-2 max-h-24 overflow-y-auto scrollbar-app">
                                {#each $installStore.form.library.paths as path (path)}
                                    <li class="flex items-center gap-2 h-9 min-w-0 max-w-full pl-3 pr-1 rounded-xl text-[13px] font-medium border border-green-500/25 bg-green-500/8 text-neutral-800 dark:text-neutral-100">
                                        <Icon icon="lucide:folder-check" width={15} class="shrink-0 text-green-600 dark:text-green-400" />
                                        <span class="min-w-0 truncate" title={path}>{path}</span>
                                        <button
                                            type="button"
                                            aria-label={$t("ui.retirer_ce_dossier")}
                                            onclick={() => removePath(path)}
                                            class="size-7 shrink-0 rounded-lg flex items-center justify-center cursor-pointer transition-colors
                                                   text-neutral-400 hover:text-red-500 hover:bg-red-500/10 dark:text-white/40 dark:hover:text-red-400"
                                        >
                                            <Icon icon="lucide:x" width={14} />
                                        </button>
                                    </li>
                                {/each}
                            </ul>
                        {/if}
                    </div>

                    <!-- Erreur serveur (réseau, 500…) et boutons -->
                    <div class="flex flex-col gap-3">
                    {#if serverError}
                        <p class="flex items-center gap-1.5 text-xs text-red-500 dark:text-red-400">
                            <Icon icon="lucide:circle-alert" width={14} class="shrink-0" />
                            {serverError}
                        </p>
                    {/if}

                    <div class="flex flex-wrap items-center justify-between gap-3 pt-1 short:pt-0">
                        <InstallButton variant="back" label={$t("common.back")} onclick={prevStep} />
                        <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
                            <InstallButton variant="ghost" label={$t("ui.passer_cette_etape")} onclick={skipStep2} />
                            <InstallButton type="submit" label={$t("common.next")} loading={submitting} />
                        </div>
                    </div>
                    </div>
                </div>
            </form>

        {/if}

        {#if $installStore.currentStep === 3}

            <!-- Étape Finalisation : récapitulatif, puis l'installation -->
            <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app">
            <div class="min-h-full flex">

                <div class="hidden md:block flex-[1_1_280px]">
                    <InstallDisc />
                </div>

                <div class="flex-[2.4_1_520px] min-w-0 flex flex-col justify-center gap-6 short:gap-4 px-5 md:pl-4 md:pr-12 pt-10 pb-7 short:pt-5 short:pb-5 md:min-h-140 short:min-h-0">

                    {#if installDone}

                        <!-- Succès : le compte existe, la session est posée -->
                        <div class="flex flex-col items-start gap-4">
                            <span aria-hidden="true" class="size-14 rounded-2xl flex items-center justify-center bg-green-500/15 border border-green-500/30 text-green-600 dark:text-green-400">
                                <Icon icon="lucide:check" width={28} />
                            </span>
                            <h1 id="install-title" class="text-[clamp(30px,3vw,42px)] leading-[1.06] font-bold tracking-[-0.045em] text-green-500 dark:text-green-400 [text-shadow:0_0_44px_rgb(0_201_80/0.55)]">
                                {$t("install_done.title")}
                            </h1>
                            <p class="max-w-155 text-[15px] leading-relaxed text-neutral-500 dark:text-[#B3BBB6]">
                                {$t("install_done.desc")}
                            </p>
                            <ul class="flex flex-col gap-3 max-w-155">
                                <li class="flex items-start gap-3 text-[14px] leading-relaxed text-neutral-600 dark:text-[#D8DEDA]">
                                    <span aria-hidden="true" class="size-8 shrink-0 rounded-xl flex items-center justify-center bg-green-500/15 border border-green-500/30 text-green-600 dark:text-green-400">
                                        <Icon icon={installedLibrary ? "lucide:refresh-cw" : "lucide:library"} width={16} />
                                    </span>
                                    <span class="pt-1">{installedLibrary ? $t("install_done.scan", { name: installedLibrary }) : $t("install_done.no_library")}</span>
                                </li>
                                <li class="flex items-start gap-3 text-[14px] leading-relaxed text-neutral-600 dark:text-[#D8DEDA]">
                                    <span aria-hidden="true" class="size-8 shrink-0 rounded-xl flex items-center justify-center bg-green-500/15 border border-green-500/30 text-green-600 dark:text-green-400">
                                        <Icon icon="lucide:smartphone" width={16} />
                                    </span>
                                    <span class="pt-1">{$t("install_done.devices")}</span>
                                </li>
                            </ul>
                            <div class="pt-2">
                                <InstallButton label={$t("install_done.open")} icon="lucide:arrow-right" emphasis onclick={openApp} />
                            </div>
                        </div>

                    {:else}

                        <InstallHeading
                            step={4}
                            total={steps.length}
                            title={$t("ui.finalisation")}
                            description={$t("ui.verifiez_le_recapitulatif_l_installation")}
                        />

                        <!-- Récapitulatif -->
                        <dl class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                            {#each recap as row (row.label)}
                                <div
                                    class="flex items-start gap-3.5 p-4 short:p-3 rounded-2xl border
                                           border-neutral-200/80 bg-neutral-50 dark:border-white/9 dark:bg-transparent dark:bg-linear-to-b dark:from-white/5 dark:to-white/1.5
                                           shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]"
                                >
                                    <span aria-hidden="true" class="size-10.5 shrink-0 rounded-xl flex items-center justify-center bg-green-500/15 border border-green-500/30 text-green-600 dark:text-green-400">
                                        <Icon icon={row.icon} width={19} />
                                    </span>
                                    <div class="flex flex-col gap-1 min-w-0">
                                        <dt class="text-[11px] font-semibold uppercase tracking-[0.12em] text-neutral-500 dark:text-[#A3ACA7]">{row.label}</dt>
                                        <dd class="text-base font-semibold wrap-anywhere">{row.value}</dd>
                                        {#if row.detail}
                                            <dd class="text-[13px] leading-snug wrap-anywhere text-neutral-500 dark:text-[#B3BBB6]">{row.detail}</dd>
                                        {/if}
                                    </div>
                                </div>
                            {/each}
                        </dl>

                        <!-- Erreur serveur (réseau, 500…) et boutons -->
                        <div class="flex flex-col gap-3">
                            {#if serverError}
                                <p class="flex items-center gap-1.5 text-xs text-red-500 dark:text-red-400">
                                    <Icon icon="lucide:circle-alert" width={14} class="shrink-0" />
                                    {serverError}
                                </p>
                            {/if}

                            <div class="flex flex-wrap items-center justify-between gap-3 pt-1 short:pt-0">
                                <InstallButton variant="back" label={$t("common.back")} disabled={installing} onclick={prevStep} />
                                <InstallButton label={$t("ui.lancer_l_installation")} icon="lucide:rocket" emphasis loading={installing} onclick={handleInstall} />
                            </div>
                        </div>

                    {/if}
                </div>
            </div>
            </div>

        {/if}

        </div>
        {/key}

        <InstallStepper steps={steps} current={$installStore.currentStep} maxReached={$installStore.maxStepReached} onselect={goTo} />
    </div>
</div>
</div>
