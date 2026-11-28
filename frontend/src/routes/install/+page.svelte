<script lang="ts">
    import Input from "$lib/components/ui/input/Input.svelte";
    import PasswordStrength from "$lib/components/ui/input/PasswordStrength.svelte";
    import Button from "$lib/components/ui/button/Button.svelte";
    import Icon from "@iconify/svelte";
    import { fly } from "svelte/transition";

    import { page } from "$app/state";
    import { goto } from "$app/navigation";

    import type { HttpResponse } from "$lib/types/common/http-response";
    import type { AdminData, LibraryData } from "$lib/types/request/install";
    import CardTitle from "$lib/components/install/CardTitle.svelte";
    import FolderExplorer from "$lib/components/install/FolderExplorer.svelte";

    import { installStore } from "$lib/stores/install/install.store";


    const steps = [
        { icon: "lucide:sparkles",       label: "Bienvenue",      description: "Présentation du serveur" },
        { icon: "lucide:user-round-cog", label: "Administrateur", description: "Création du compte" },
        { icon: "lucide:folder-search",  label: "Bibliothèque",   description: "Dossiers musicaux" },
        { icon: "lucide:check-check",    label: "Finalisation",   description: "Prêt à écouter" },
    ];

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
            errors.install_token = "Saisissez le code affiché dans la console du serveur.";
            showTokenField = true;
            return;
        }

        submitting = true;

        try {
            const res = await fetch("/api/install/token/verify", {
                headers: { "X-Install-Token": $installStore.token.trim() },
            });

            if (!res.ok) {
                errors.install_token = "Le serveur ne répond pas. Réessayez dans un instant.";
                return;
            }

            const valid: boolean = await res.json();

            if (!valid) {
                errors.install_token = "Code d'installation invalide.";
                showTokenField = true;
                return;
            }

            $installStore.token = $installStore.token.trim();
            nextStep();
        } catch {
            errors.install_token = "Impossible de contacter le serveur.";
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
            errors.password_confirm = "Les deux mots de passe ne correspondent pas.";
            return;
        }

        submitting = true;

        try {
            const res = await fetch("/api/install/validate/admin", {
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
                serverError = "Code d'installation invalide ou installation déjà effectuée.";
                return;
            }

            if (!res.ok) {
                serverError = "Le serveur ne répond pas. Réessayez dans un instant.";
                return;
            }

            const result: HttpResponse<AdminData> = await res.json();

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

            nextStep();
        } catch {
            serverError = "Impossible de contacter le serveur.";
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
            const res = await fetch("/api/install/validate/library", {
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
                serverError = "Code d'installation invalide ou installation déjà effectuée.";
                return;
            }

            if (!res.ok) {
                serverError = "Le serveur ne répond pas. Réessayez dans un instant.";
                return;
            }

            const result: HttpResponse<LibraryData> = await res.json();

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
            serverError = "Impossible de contacter le serveur.";
        } finally {
            submitting = false;
        }
    }

    // ─── Finalisation (step 3) ───
    let installing = $state(false);
    let installDone = $state(false);

    // Récapitulatif affiché avant le grand saut
    const recap = $derived([
        {
            icon: "lucide:server",
            label: "Serveur",
            value: $installStore.form.server.name,
            detail: null as string | null,
        },
        {
            icon: "lucide:user-round-cog",
            label: "Compte administrateur",
            value: $installStore.form.admin.username,
            detail: $installStore.form.admin.email,
        },
        {
            icon: "lucide:circle-user-round",
            label: "Profil d'écoute",
            value: $installStore.form.profil.name || $installStore.form.admin.username,
            detail: $installStore.form.profil.name ? null : "Reprend le nom du compte (étape passée).",
        },
        {
            icon: "lucide:library",
            label: "Bibliothèque",
            value: $installStore.form.library.name || "Aucune pour l'instant",
            detail: $installStore.form.library.paths.length > 0
                ? `${$installStore.form.library.paths.length} dossier(s) — le scan démarrera depuis le tableau de bord.`
                : "Vous pourrez la créer plus tard dans les réglages.",
        },
    ]);

    async function handleInstall() {
        errors = {};
        serverError = null;

        installing = true;

        try {
            const res = await fetch("/api/install/run", {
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
                serverError = "Code d'installation invalide ou installation déjà effectuée.";
                return;
            }

            if (!res.ok) {
                serverError = "Le serveur ne répond pas. Réessayez dans un instant.";
                return;
            }

            const result: HttpResponse<boolean> = await res.json();

            if (!result.valid) {
                //Les messages s'afficheront sous les champs en revenant en arrière
                errors = result.errors;
                serverError = "La validation finale a échoué — revenez vérifier les étapes précédentes.";
                return;
            }

            //La session est posée en cookie par le serveur : on est connecté
            installDone = true;

            setTimeout(() => {
                installStore.clear();
                goto("/account");
            }, 1800);
        } catch {
            serverError = "Impossible de contacter le serveur.";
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

    // Arguments mis en avant sur l'écran de bienvenue
    const features = [
        { icon: "lucide:disc-3",    title: "DSD natif",             description: "Lecture bit-perfect, sans conversion." },
        { icon: "lucide:speaker",   title: "SACD multicanal",       description: "Vos couches multicanales prises en charge." },
        { icon: "lucide:cast",      title: "Serveur DLNA",          description: "Diffusez sur tous vos appareils." },
        { icon: "lucide:mic-vocal", title: "Paroles synchronisées", description: "Les lyrics défilent en temps réel." },
    ];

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

<div class="relative flex-1 flex items-center justify-center px-4 md:px-10 pb-8 min-h-0">
    <div
      class="w-full max-w-5xl h-full max-h-184
             flex flex-col md:flex-row overflow-hidden
             rounded-2xl
             bg-white/70 dark:bg-neutral-900/60
             backdrop-blur-xl
             border
             border-neutral-200/60
             dark:border-neutral-800/60
             shadow-2xl shadow-emerald-500/5"
    >

      <aside
        class="md:w-76 shrink-0
               md:flex md:flex-col
               px-5 md:px-7 py-5 md:py-8
               border-b md:border-b-0 md:border-r
               border-neutral-200/60
               dark:border-neutral-800/60
               bg-neutral-50/50 dark:bg-neutral-950/30"
      >

        <div class="hidden md:block mb-7">

          <p
            class="text-[11px] font-semibold uppercase tracking-wider
                   text-neutral-400 dark:text-neutral-500"
          >
            Configuration
          </p>

          <!-- Progression globale -->
          <div class="mt-3 flex items-center gap-3">

            <div
              class="flex-1 h-1 rounded-full overflow-hidden
                     bg-neutral-200/70 dark:bg-neutral-800/70"
            >
              <div
                class="h-full rounded-full
                       bg-linear-to-r from-emerald-400 to-emerald-600
                       transition-all duration-500"
                style="width: {(($installStore.currentStep + 1) / steps.length) * 100}%"
              ></div>
            </div>

            <span
              class="text-[11px] font-medium tabular-nums
                     text-neutral-400 dark:text-neutral-500"
            >
              {$installStore.currentStep + 1}/{steps.length}
            </span>

          </div>

        </div>


        <div class="relative">

          <!-- Rail vertical continu derrière les icônes (desktop) -->
          <div
            aria-hidden="true"
            class="hidden md:block
                   absolute left-8 top-6 bottom-6 w-px
                   bg-neutral-200/80 dark:bg-neutral-800/80"
          ></div>

          <!-- Remplissage émeraude du rail au fil de la progression -->
          <div
            aria-hidden="true"
            class="hidden md:block
                   absolute left-8 top-6 w-px
                   bg-linear-to-b from-emerald-400 to-emerald-500
                   transition-all duration-500"
            style="height: calc((100% - 3rem) * {$installStore.currentStep / (steps.length - 1)})"
          ></div>


          <ol class="relative flex md:flex-col gap-2 md:gap-1.5">

          {#each steps as step, i}

            {@const isDone = i < $installStore.currentStep}
            {@const isCurrent = i === $installStore.currentStep}
            {@const isClickable = i <= $installStore.maxStepReached && !isCurrent}

            <li class="flex-1 md:flex-none">

              <button
                type="button"
                disabled={!isClickable}
                onclick={() => goTo(i)}
                class="w-full flex items-center gap-3.5
                       px-3 py-3 rounded-xl
                       text-left
                       transition-all duration-300

                       {isCurrent
                         ? 'bg-emerald-500/10 ring-1 ring-emerald-500/20'
                         : ''}

                       {isClickable
                         ? 'cursor-pointer hover:bg-neutral-100 dark:hover:bg-white/5'
                         : 'cursor-default'}"
              >

                <!-- Icône : coche sur les étapes complétées -->
                <div class="relative shrink-0">

                  {#if isCurrent}
                    <span
                      aria-hidden="true"
                      class="absolute inset-0 rounded-xl
                             bg-emerald-500/40 blur-md
                             animate-pulse
                             pointer-events-none"
                    ></span>
                  {/if}

                  <div
                    class="relative w-10 h-10 rounded-xl
                           flex items-center justify-center
                           transition-all duration-300

                           {isCurrent
                             ? 'bg-linear-to-br from-emerald-500 to-emerald-600 text-white shadow-lg shadow-emerald-500/30 scale-105'
                             : isDone
                               ? 'bg-emerald-100 dark:bg-emerald-950 text-emerald-600 dark:text-emerald-400'
                               : 'bg-neutral-200 dark:bg-neutral-800 text-neutral-400 dark:text-neutral-500'}"
                  >
                    <Icon icon={isDone ? "lucide:check" : step.icon} width={17} />
                  </div>

                </div>

                <!-- Libellés (masqués sur mobile) -->
                <div class="hidden md:block min-w-0">

                  <p
                    class="text-sm font-semibold truncate
                           transition-colors duration-300

                           {isCurrent
                             ? 'text-emerald-600 dark:text-emerald-400'
                             : isDone
                               ? 'text-neutral-700 dark:text-neutral-300'
                               : 'text-neutral-500 dark:text-neutral-400'}"
                  >
                    {step.label}
                  </p>

                  <p
                    class="text-xs truncate
                           text-neutral-400 dark:text-neutral-500
                           {!isCurrent && !isDone ? 'opacity-70' : ''}"
                  >
                    {step.description}
                  </p>

                </div>
              </button>
            </li>


          {/each}
          </ol>
        </div>


        <!-- Pied de colonne : aide + version -->
        <div class="hidden md:block mt-auto pt-6">

          <a
            href="https://rustmusic.dev"
            target="_blank"
            rel="noopener"
            class="group flex items-center gap-3
                   p-3 rounded-xl

                   bg-white/50 dark:bg-neutral-900/40

                   border
                   border-neutral-200/60
                   dark:border-neutral-800/60

                   hover:border-emerald-500/30
                   dark:hover:border-emerald-500/30

                   transition-colors duration-200"
          >

            <div
              class="w-9 h-9 shrink-0 rounded-lg
                     flex items-center justify-center
                     bg-emerald-500/10
                     text-emerald-500"
            >
              <Icon icon="lucide:life-buoy" width={17} />
            </div>

            <div class="min-w-0">

              <p
                class="text-[13px] font-semibold
                       text-neutral-700 dark:text-neutral-200"
              >
                Besoin d'aide ?
              </p>

              <p
                class="text-[11px] truncate
                       text-neutral-400 dark:text-neutral-500"
              >
                Documentation &amp; communauté
              </p>

            </div>

            <Icon
              icon="lucide:arrow-up-right"
              width={14}
              class="ml-auto shrink-0
                     text-neutral-400 dark:text-neutral-600
                     group-hover:text-emerald-500
                     transition-colors duration-200"
            />

          </a>

          <p
            class="mt-3 text-center text-[10px]
                   text-neutral-400/80 dark:text-neutral-600"
          >
            RustMusic Server · v0.1.0 · GPL-3.0
          </p>

        </div>
      </aside>

      <!-- En-tête et navigation restent visibles : seule la zone de
           contenu de chaque étape défile -->
      <section
        class="flex-1 min-w-0 min-h-0 flex flex-col px-6 md:px-12 py-8">

        <!-- Le contenu glisse à chaque changement d'étape -->
        {#key $installStore.currentStep}
        <div class="flex-1 min-h-0 flex flex-col" in:fly={{ y: 12, duration: 300 }}>

        {#if $installStore.currentStep === 0}

            <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app">
            <div class="min-h-full flex flex-col items-center justify-center text-center">

                <!-- Icône -->
                <div
                    class="w-16 h-16 mb-6
                           rounded-2xl
                           flex items-center justify-center

                           bg-linear-to-br
                           from-emerald-500 to-emerald-600

                           text-white
                           shadow-lg shadow-emerald-500/30"
                >
                    <Icon icon="lucide:headphones" width={30} />
                </div>


                <!-- Titre -->
                <h1
                    class="text-3xl font-bold tracking-tight
                           text-neutral-800 dark:text-neutral-50
                           mb-2"
                >
                    Bienvenue sur
                    <span
                        class="text-transparent bg-clip-text
                               bg-linear-to-r
                               from-emerald-400 to-emerald-600"
                    >
                        RustMusic
                    </span>
                </h1>


                <!-- Sous-titre -->
                <p
                    class="text-sm
                           text-neutral-500 dark:text-neutral-400
                           max-w-md mb-8 leading-relaxed"
                >
                    Votre serveur musical audiophile est presque prêt.
                    Cet assistant configure l'essentiel en quelques étapes,
                    comptez à peine deux minutes.
                </p>


                <!-- Features -->
                <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 mb-8 w-full text-left">

                    {#each features as feature}

                        <div
                            class="flex items-start gap-3
                                   p-3.5 rounded-xl
                                   bg-neutral-50 dark:bg-neutral-950/40
                                   border
                                   border-neutral-200/60
                                   dark:border-neutral-800/60
                                   hover:border-emerald-500/30
                                   dark:hover:border-emerald-500/30
                                   transition-colors duration-200"
                        >

                            <div
                                class="w-9 h-9 shrink-0 rounded-lg
                                       flex items-center justify-center
                                       bg-emerald-500/10
                                       text-emerald-500"
                            >
                                <Icon icon={feature.icon} width={17} />
                            </div>

                            <div class="min-w-0">

                                <p
                                    class="text-[13px] font-semibold
                                           text-neutral-800 dark:text-neutral-100"
                                >
                                    {feature.title}
                                </p>

                                <p
                                    class="text-[11px] leading-relaxed
                                           text-neutral-500 dark:text-neutral-400"
                                >
                                    {feature.description}
                                </p>
                            </div>
                        </div>
                    {/each}

                </div>

                <!-- Code d'installation : masqué quand il arrive par l'URL
                     (navigateur ouvert par le serveur lui-même) -->
                {#if showTokenField}
                    <Input
                        label="Code d'installation"
                        name="install_token"
                        icon="lucide:key-round"
                        placeholder="Ex : 3f6c1c9a-…"
                        hint="Affiché dans la console du serveur à son démarrage."
                        required
                        clearable
                        bind:value={$installStore.token}
                        error={errors.install_token}
                        class="w-full max-w-sm mx-auto mb-6 text-left"
                    />
                {/if}

                <Button
                    label="Commencer l'installation"
                    iconRight="lucide:arrow-right"
                    onclick={startInstall}
                    loading={submitting}
                />

                <!-- Note -->
                <p
                    class="mt-4
                           text-[11px]
                           text-neutral-400 dark:text-neutral-500
                           flex items-center gap-1.5"
                >
                    <Icon icon="lucide:shield-check" width={12} />

                    Vos données restent chez vous, sur votre propre serveur.
                </p>

            </div>
            </div>

        {/if}

        {#if $installStore.currentStep === 1}
            <form
                class="flex-1 min-h-0 flex flex-col"
                onsubmit={handleSubmitStep1}>
                <div class="flex-1 min-h-0 flex flex-col">

                    <CardTitle
                        title="Compte administrateur"
                        description="Ce compte aura tous les droits sur le serveur :
                            gestion des bibliothèques, des utilisateurs et des réglages."
                    />

                    <!-- Formulaire — seule cette zone défile -->
                    <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pr-2 flex flex-col gap-5">

                        <Input
                            label="Nom du serveur"
                            name="server_name"
                            icon="lucide:server"
                            placeholder="Ex : RustMusic du salon, Serveur Hi-Fi, NAS Musique…"
                            hint="Le nom affiché sur votre réseau et vos appareils DLNA."
                            required
                            bind:value={$installStore.form.server.name}
                            error={errors.server_name}
                        />


                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">

                            <Input
                                label="Nom d'utilisateur"
                                name="username"
                                icon="lucide:user"
                                placeholder="Ex : admin, david, melomane…"
                                hint="Lettres, chiffres, tirets et underscores."
                                autocomplete="username"
                                required
                                bind:value={$installStore.form.admin.username}
                                error={errors.username}
                            />

                            <Input
                                label="Email"
                                name="email"
                                type="email"
                                icon="lucide:mail"
                                placeholder="Ex : prenom.nom@domaine.com"
                                hint="Sert à récupérer votre compte."
                                autocomplete="email"
                                required
                                bind:value={$installStore.form.admin.email}
                                error={errors.email}
                            />

                        </div>


                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">

                            <Input
                                label="Mot de passe"
                                name="password"
                                type="password"
                                icon="lucide:lock"
                                placeholder="8 caractères minimum"
                                hint="Mélangez majuscules, chiffres et caractères spéciaux."
                                autocomplete="new-password"
                                required
                                bind:value={$installStore.form.admin.password}
                                error={errors.password}
                            />

                            <Input
                                label="Confirmation"
                                name="password_confirm"
                                type="password"
                                icon="lucide:lock-keyhole"
                                placeholder="Retapez le même mot de passe"
                                autocomplete="new-password"
                                required
                                bind:value={$installStore.form.admin.password_confirm}
                                error={errors.password_confirm}
                            />

                        </div>

                        <PasswordStrength
                            password={$installStore.form.admin.password}
                            showCriteria
                            class="-mt-1"
                        />

                    </div>


                    <!-- Erreur serveur (réseau, 500…) -->
                    {#if serverError}
                        <p class="mt-4 flex items-center gap-1.5 text-xs text-red-500">
                            <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                            {serverError}
                        </p>
                    {/if}


                    <!-- Navigation -->
                    <div class="mt-auto pt-6 flex items-center justify-between">

                        <Button
                            label="Retour"
                            variant="ghost"
                            icon="lucide:arrow-left"
                            onclick={prevStep}
                        />

                        <Button
                            type="submit"
                            label="Suivant"
                            iconRight="lucide:arrow-right"
                            loading={submitting}
                        />

                    </div>

                </div>
            </form>
        {/if}

        {#if $installStore.currentStep === 2}
            <form
                class="flex-1 min-h-0 flex flex-col"
                onsubmit={handleSubmitStep2}>
                <div class="flex-1 min-h-0 flex flex-col">

                    <CardTitle
                        title="Profil &amp; bibliothèque"
                        description="Créez votre profil d'écoute et indiquez où vit votre musique.
                            Vous pourrez ajouter d'autres bibliothèques plus tard."
                    />

                    <!-- Formulaire — seule cette zone défile -->
                    <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pr-2 flex flex-col gap-5">

                        <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">

                            <Input
                                label="Nom du profil"
                                name="profil_name"
                                icon="lucide:circle-user-round"
                                placeholder="Ex : David, Salon, Invités…"
                                hint="Le profil porte vos favoris, playlists et historique."
                                required
                                bind:value={$installStore.form.profil.name}
                                error={errors.profil_name}
                            />

                            <Input
                                label="Nom de la bibliothèque"
                                name="library_name"
                                icon="lucide:library"
                                placeholder="Ex : Ma musique, Vinyles rippés, Jazz…"
                                required
                                bind:value={$installStore.form.library.name}
                                error={errors.library_name}
                            />

                        </div>


                        <!-- Dossiers musicaux -->
                        <div class="flex flex-col gap-1.5">

                            <span
                                class="text-[11px] font-semibold uppercase tracking-wider
                                       text-neutral-500 dark:text-neutral-400"
                            >
                                Dossiers musicaux <span class="text-red-500">*</span>
                            </span>

                            <FolderExplorer onadd={addPath} token={$installStore.token} />

                            {#if errors.paths}
                                <p class="flex items-center gap-1.5 text-xs text-red-500">
                                    <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                                    {errors.paths}
                                </p>
                            {/if}

                            <!-- Dossiers retenus -->
                            {#if $installStore.form.library.paths.length > 0}
                                <ul class="mt-1 flex flex-col gap-1.5">

                                    {#each $installStore.form.library.paths as path}
                                        <li
                                            class="flex items-center gap-2.5
                                                   px-3 py-2 rounded-xl
                                                   text-[13px]

                                                   bg-emerald-500/5
                                                   border border-emerald-500/20

                                                   text-neutral-700 dark:text-neutral-200"
                                        >
                                            <Icon
                                                icon="lucide:folder-check"
                                                width={15}
                                                class="shrink-0 text-emerald-500"
                                            />

                                            <span class="flex-1 min-w-0 truncate">{path}</span>

                                            <Button
                                                icon="lucide:x"
                                                variant="danger-ghost"
                                                size="sm"
                                                aria-label="Retirer ce dossier"
                                                onclick={() => removePath(path)}
                                                class="shrink-0"
                                            />
                                        </li>
                                    {/each}

                                </ul>
                            {/if}

                        </div>

                    </div>

                    <!-- Erreur serveur (réseau, 500…) -->
                    {#if serverError}
                        <p class="mt-4 flex items-center gap-1.5 text-xs text-red-500">
                            <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                            {serverError}
                        </p>
                    {/if}

                    <!-- Navigation -->
                    <div class="mt-auto pt-6 flex items-center justify-between">

                        <Button
                            label="Retour"
                            variant="ghost"
                            icon="lucide:arrow-left"
                            onclick={prevStep}
                        />

                        <div class="flex items-center gap-1.5">

                            <Button
                                label="Passer cette étape"
                                variant="ghost"
                                onclick={skipStep2}
                            />

                            <Button
                                type="submit"
                                label="Suivant"
                                iconRight="lucide:arrow-right"
                                loading={submitting}
                            />

                        </div>
                    </div>
                </div>
            </form>
        {/if}

        {#if $installStore.currentStep === 3}

            <div class="flex-1 min-h-0 flex flex-col">

                {#if installDone}

                    <!-- Succès : le compte existe, la session est posée -->
                    <div class="flex-1 flex flex-col items-center justify-center text-center">

                        <div
                            class="w-16 h-16 mb-6
                                   rounded-2xl
                                   flex items-center justify-center
                                   bg-linear-to-br
                                   from-emerald-500 to-emerald-600
                                   text-white
                                   shadow-lg shadow-emerald-500/30"
                        >
                            <Icon icon="lucide:check" width={30} />
                        </div>

                        <h2
                            class="text-2xl font-bold tracking-tight
                                   text-neutral-800 dark:text-neutral-50
                                   mb-2"
                        >
                            Serveur installé !
                        </h2>

                        <p
                            class="text-sm
                                   text-neutral-500 dark:text-neutral-400
                                   max-w-md mb-8 leading-relaxed"
                        >
                            Votre compte est créé et vous êtes connecté.
                            Direction votre tableau de bord…
                        </p>

                        <Icon
                            icon="lucide:loader-circle"
                            width={20}
                            class="animate-spin text-emerald-500"
                        />

                    </div>

                {:else}

                    <CardTitle
                        title="Finalisation"
                        description="Vérifiez le récapitulatif : l'installation crée le compte,
                            le profil et la bibliothèque, puis vous connecte."
                    />

                    <!-- Récapitulatif -->
                    <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pr-2 flex flex-col gap-3">

                        {#each recap as row}

                            <div
                                class="flex items-start gap-3
                                       p-4 rounded-xl
                                       bg-neutral-50 dark:bg-neutral-950/40
                                       border
                                       border-neutral-200/60
                                       dark:border-neutral-800/60"
                            >

                                <div
                                    class="w-9 h-9 shrink-0 rounded-lg
                                           flex items-center justify-center
                                           bg-emerald-500/10
                                           text-emerald-500"
                                >
                                    <Icon icon={row.icon} width={17} />
                                </div>

                                <div class="min-w-0">

                                    <p
                                        class="text-[11px] font-semibold uppercase tracking-wider
                                               text-neutral-400 dark:text-neutral-500"
                                    >
                                        {row.label}
                                    </p>

                                    <p
                                        class="text-sm font-medium
                                               text-neutral-800 dark:text-neutral-100
                                               break-words"
                                    >
                                        {row.value}
                                    </p>

                                    {#if row.detail}
                                        <p
                                            class="text-[11px] leading-relaxed
                                                   text-neutral-500 dark:text-neutral-400"
                                        >
                                            {row.detail}
                                        </p>
                                    {/if}

                                </div>

                            </div>

                        {/each}

                    </div>


                    <!-- Erreur serveur (réseau, 500…) -->
                    {#if serverError}
                        <p class="mt-4 flex items-center gap-1.5 text-xs text-red-500">
                            <Icon icon="heroicons:exclamation-circle" class="w-3.5 h-3.5 shrink-0" />
                            {serverError}
                        </p>
                    {/if}


                    <!-- Navigation -->
                    <div class="mt-auto pt-6 flex items-center justify-between">

                        <Button
                            label="Retour"
                            variant="ghost"
                            icon="lucide:arrow-left"
                            disabled={installing}
                            onclick={prevStep}
                        />

                        <Button
                            label="Lancer l'installation"
                            icon="lucide:rocket"
                            size="lg"
                            loading={installing}
                            onclick={handleInstall}
                        />

                    </div>

                {/if}

            </div>

        {/if}

        </div>
        {/key}

      </section>
    </div>
  </div>
