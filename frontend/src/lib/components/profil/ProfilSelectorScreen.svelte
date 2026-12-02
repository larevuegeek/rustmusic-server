<script lang="ts">
  // « Qui écoute ? » en plein écran (ProfilSelectorPopin de la 0.4) : les profils du compte en
  // grandes vignettes ; un clic choisit celui de cet appareil (en-tête X-Profil-Id), « Gérer les profils »
  // et « Ajouter » ouvrent la fiche (nom, couleur, image), suppression confirmée par un mot tapé.
  import Icon from "@iconify/svelte";
  import { invalidateAll } from "$app/navigation";
  import { page } from "$app/state";
  import { fade, scale } from "svelte/transition";

  import { t } from "$lib/i18n/i18n";
  import { apiFetch } from "$lib/api/http";
  import { sendJson } from "$lib/api/json";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import { profilPopinStore } from "$lib/stores/profil/profilPopin.store";
  import type { MeData, ProfilData } from "$lib/types/response/account";
  import { motion } from "$lib/utils/motion";
  import { portal } from "$lib/utils/portal";
  import { PROFIL_COLORS as PALETTE, PROFIL_ICON_IDS } from "$lib/config/profilIcons";
  import ProfilIcon from "$lib/components/profil/ProfilIcon.svelte";
  import LogoRustMusic from "$lib/components/ui/logo/LogoRustMusic.svelte";
  import { tick } from "svelte";

  // Une couleur venue d'ailleurs (ancien profil) reste proposée en tête.

  const me = $derived(page.data.me as MeData | undefined);
  const profils = $derived(me?.profils ?? []);
  const courant = $derived(profils.find((p) => p.id === $activeProfil) ?? profils[0] ?? null);

  let mode = $state<"select" | "create" | "edit">("select");
  // « Gérer les profils » : un clic sur une vignette ouvre sa fiche au lieu de choisir le profil.
  let gestion = $state(false);
  let grille = $state<HTMLElement>();
  let name = $state("");
  let color = $state(PALETTE[0]);
  // Avatar en icône (config/profilIcons) ; null : l'initiale du nom.
  let icone = $state<string | null>(null);
  let roleFiche = $state<string | null>(null);
  let editId = $state<number | null>(null);
  // Image actuelle du profil édité (nom de fichier côté serveur), et celle choisie, pas encore envoyée.
  let avatarActuel = $state<string | null>(null);
  let fichier = $state<File | null>(null);
  let apercu = $state<string | null>(null);
  let retirerAvatar = $state(false);
  let isSubmitting = $state(false);
  let errorName = $state<string | null>(null);
  let showDeleteConfirm = $state(false);
  let deleteConfirmText = $state("");
  let input = $state<HTMLInputElement>();

  const glow = $derived(`${color}99`);
  const initiale = $derived((name.trim().charAt(0) || "?").toUpperCase());
  const couleurs = $derived(PALETTE.includes(color) ? PALETTE : [color, ...PALETTE]);
  // Mot à taper pour supprimer, et l'avertissement coupé autour de lui.
  const motSuppression = $derived($t("profil.delete_word").toLowerCase());
  const avertissement = $derived([...$t("profil.delete_warning").split("{word}"), ""]);
  // Le profil 1 et le dernier du compte restent (règle du serveur).
  const supprimable = $derived(mode === "edit" && editId !== null && editId !== 1 && profils.length > 1);

  const avatarUrl = (p: ProfilData) => (p.avatar ? `/api/account/profils/${p.id}/avatar?v=${encodeURIComponent(p.avatar)}` : null);
  const imageFiche = $derived(apercu ?? (!retirerAvatar && editId && avatarActuel ? `/api/account/profils/${editId}/avatar?v=${encodeURIComponent(avatarActuel)}` : null));

  function resetImage() {
    if (apercu) URL.revokeObjectURL(apercu);
    apercu = null;
    fichier = null;
    retirerAvatar = false;
  }

  function switchToCreate() {
    mode = "create";
    name = "";
    color = PALETTE[0];
    icone = null;
    roleFiche = null;
    editId = null;
    avatarActuel = null;
    resetImage();
    errorName = null;
  }

  function switchToEdit(p: ProfilData) {
    mode = "edit";
    name = p.name;
    color = p.color;
    icone = p.icon;
    roleFiche = p.role;
    editId = p.id;
    avatarActuel = p.avatar;
    resetImage();
    errorName = null;
  }

  function back() {
    mode = "select";
    errorName = null;
    showDeleteConfirm = false;
    deleteConfirmText = "";
    resetImage();
  }

  function close() {
    gestion = false;
    profilPopinStore.close();
    setTimeout(back, 200);
  }

  async function selectProfile(p: ProfilData) {
    if (p.id === courant?.id) return close();
    activeProfil.set(p.id);
    close();
    await invalidateAll();
  }

  // Image choisie sur l'appareil : aperçu tout de suite, envoi à l'enregistrement.
  function chooseAvatar(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const file = el.files?.[0];
    el.value = "";
    if (!file) return;
    if (!file.type.startsWith("image/") || file.size > 5 * 1024 * 1024) {
      errorName = $t("msg.image_refusee_jpeg_png_webp_ou_gif_5_mo");
      return;
    }
    resetImage();
    fichier = file;
    apercu = URL.createObjectURL(file);
  }

  /** Une icône (ou l'initiale) : elle remplace l'image, choisie ou déjà en place. */
  function chooseIcon(id: string | null) {
    resetImage();
    if (avatarActuel) retirerAvatar = true;
    icone = id;
  }

  function removeAvatar() {
    resetImage();
    retirerAvatar = true;
  }

  /** Envoie l'image choisie, ou retire l'actuelle ; un message si le serveur refuse. */
  async function syncAvatar(id: number): Promise<boolean> {
    if (fichier) {
      const body = new FormData();
      body.append("avatar", fichier);
      try {
        const res = await apiFetch(`/api/account/profils/${id}/avatar`, { method: "POST", body });
        if (!res.ok) {
          errorName = $t("msg.image_refusee_jpeg_png_webp_ou_gif_5_mo");
          return false;
        }
      } catch {
        errorName = $t("msg.impossible_de_contacter_le_serveur");
        return false;
      }
    } else if (retirerAvatar && avatarActuel) {
      const { result, error } = await sendJson<boolean>(`/api/account/profils/${id}/avatar`, "DELETE");
      if (error || !result?.valid) {
        errorName = error ?? $t("profil.avatar_error");
        return false;
      }
    }
    return true;
  }

  async function submit(e?: SubmitEvent) {
    e?.preventDefault();
    errorName = null;
    if (!name.trim()) {
      errorName = $t("forms.name_required");
      return;
    }

    isSubmitting = true;
    const body = { name: name.trim(), color, icon: icone ?? "" };
    const { result, error } =
      mode === "edit" && editId
        ? await sendJson<boolean>(`/api/account/profils/${editId}`, "PUT", body)
        : await sendJson<number>("/api/account/profils", "POST", body);

    if (error || !result) {
      errorName = error ?? $t("forms.error_generic");
    } else if (!result.valid) {
      errorName = result.errors.name ?? result.errors.color ?? $t("forms.error_generic");
    } else {
      const id = mode === "edit" ? editId : (result.data as number | null);
      const ok = id ? await syncAvatar(id) : true;
      await invalidateAll();
      if (ok) back();
    }
    isSubmitting = false;
  }

  async function handleDelete() {
    if (!editId) return;
    isSubmitting = true;
    const { result, error } = await sendJson<boolean>(`/api/account/profils/${editId}`, "DELETE");
    isSubmitting = false;
    if (error || !result?.valid) {
      errorName = error ?? result?.errors.profil ?? $t("msg.ce_profil_n_a_pas_pu_etre_supprime");
      return;
    }
    if ($activeProfil === editId) activeProfil.set(null);
    back();
    await invalidateAll();
  }

  // À l'ouverture (et au retour d'une fiche) : le profil actif a le focus, Entrée l'ouvre.
  $effect(() => {
    if (!$profilPopinStore || mode !== "select" || !grille) return;
    void tick().then(() => {
      const tuiles = [...(grille?.querySelectorAll<HTMLElement>(".tuile") ?? [])];
      (grille?.querySelector<HTMLElement>('[aria-current="true"]') ?? tuiles[0])?.focus({ preventScroll: true });
    });
  });

  function onKeydown(e: KeyboardEvent) {
    if (!$profilPopinStore) return;
    if (e.key === "Escape") {
      if (mode !== "select") back();
      else if (gestion) gestion = false;
      else close();
      return;
    }
    // Flèches : d'une vignette à l'autre
    if (mode !== "select" || !grille) return;
    const tuiles = [...grille.querySelectorAll<HTMLElement>(".tuile")];
    const i = tuiles.indexOf(document.activeElement as HTMLElement);
    const suivant = e.key === "ArrowRight" || e.key === "ArrowDown";
    if (!suivant && e.key !== "ArrowLeft" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const j = i < 0 ? 0 : suivant ? Math.min(i + 1, tuiles.length - 1) : Math.max(i - 1, 0);
    tuiles[j]?.focus();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if $profilPopinStore}
  <div
    use:portal
    class="profil-ecran home-maquette fixed inset-0 z-100 overflow-y-auto scrollbar-app
           bg-[#f6f4ef]/97 dark:bg-[#030504]/97 backdrop-blur-md"
    role="dialog"
    aria-modal="true"
    aria-label={$t("profil.who_listens")}
    transition:fade={{ duration: motion(180) }}
  >
    <!-- Halo de la couleur d'accent, en haut et en bas -->
    <div class="fixed inset-0 pointer-events-none" aria-hidden="true"
         style="background: radial-gradient(900px 520px at 50% -8%, color-mix(in oklab, var(--rg-g) 20%, transparent), transparent 70%),
                            radial-gradient(700px 500px at 50% 118%, color-mix(in oklab, var(--rg-g) 8%, transparent), transparent 70%);"></div>

    {#if mode === "select"}
      <!-- Sélection du profil -->
      <div class="relative min-h-full flex flex-col" in:fade={{ duration: motion(160) }}>
        <header class="flex flex-wrap items-center justify-between gap-4 px-5 sm:px-10 py-5 sm:py-7">
          <LogoRustMusic width={150} />
          <div class="flex items-center gap-2">
            {#if gestion}
              <button type="button" onclick={() => (gestion = false)}
                      class="h-11 px-5 rounded-xl text-sm font-semibold cursor-pointer transition-[filter] hover:brightness-108
                             bg-(--rg-g) text-(--rg-on-g) shadow-[inset_0_1px_0_rgba(255,255,255,0.5),0_10px_24px_-8px_color-mix(in_oklab,var(--rg-g)_70%,transparent)]">
                {$t("profil.done")}
              </button>
            {:else}
              <button type="button" onclick={() => (gestion = true)}
                      class="h-11 pl-3.5 pr-4.5 rounded-xl flex items-center gap-2.25 text-sm font-semibold cursor-pointer transition-colors
                             border border-(--rg-bd) bg-(--rg-carte)/70 dark:bg-white/5 text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-white/9">
                <Icon icon="lucide:pencil" width="17" />{$t("profil.manage")}
              </button>
            {/if}
            <button type="button" onclick={close} aria-label={$t("common.close")} title={$t("common.close")}
                    class="size-11 rounded-xl flex items-center justify-center cursor-pointer transition-colors
                           text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-white/8">
              <Icon icon="material-symbols:close-rounded" width="22" />
            </button>
          </div>
        </header>

        <main class="flex-1 flex flex-col items-center justify-center gap-14 px-6 pt-6 pb-10">
          <div class="flex flex-col items-center gap-3.5 text-center max-w-160">
            <h2 id="profil_titre" class="text-[40px] sm:text-[60px] leading-[1.07] font-extrabold tracking-[-0.04em] text-(--rg-tx)">
              {gestion ? $t("profil.manage") : $t("profil.who_listens")}
            </h2>
            <p class="text-[17px] leading-6.5 text-(--rg-mu)">{gestion ? $t("profil.manage_desc") : $t("profil.select_desc")}</p>
          </div>

          <div bind:this={grille} class="flex flex-wrap justify-center gap-6 sm:gap-10 max-w-275" role="group" aria-labelledby="profil_titre">
            {#each profils as p (p.id)}
              <button
                type="button"
                class="tuile group flex flex-col items-center gap-4.5 cursor-pointer outline-none"
                aria-label={gestion ? $t("profil.edit_aria", { name: p.name }) : $t("profil.open_aria", { name: p.name })}
                aria-current={courant?.id === p.id ? "true" : undefined}
                onclick={() => (gestion ? switchToEdit(p) : selectProfile(p))}
              >
                <span class="visage relative size-33 sm:size-44 rounded-[28px] sm:rounded-[36px] overflow-hidden flex items-center justify-center text-white"
                      style="background: {p.color}; --lueur: {p.color}8c;">
                  {#if avatarUrl(p)}
                    <img src={avatarUrl(p)} alt="" class="absolute inset-0 w-full h-full object-cover" draggable="false" />
                  {:else if p.icon}
                    <ProfilIcon id={p.icon} class="relative size-16 sm:size-21" trait={1.5} />
                  {:else}
                    <span class="relative text-[64px] sm:text-[84px] leading-none font-extrabold tracking-[-0.04em]">{(p.name.trim().charAt(0) || "?").toUpperCase()}</span>
                  {/if}
                  {#if gestion}
                    <span class="absolute inset-0 flex items-center justify-center bg-[#030504]/55">
                      <span class="size-14 rounded-full flex items-center justify-center bg-white/14 border border-white/30">
                        <Icon icon="lucide:pencil" width="24" />
                      </span>
                    </span>
                  {/if}
                </span>
                <span class="flex flex-col items-center gap-2 min-h-14">
                  <span class="max-w-33 sm:max-w-44 truncate text-lg font-semibold text-(--rg-tx2) group-hover:text-(--rg-tx) group-focus-visible:text-(--rg-tx)">{p.name}</span>
                  {#if p.role === "admin"}
                    <span class="h-6 pl-2 pr-2.5 rounded-full flex items-center gap-1.5 text-xs font-semibold border border-amber-400/30 bg-amber-500/12 text-amber-700 dark:text-amber-300">
                      <Icon icon="lucide:crown" width="13" />{$t("profil.admin")}
                    </span>
                  {/if}
                </span>
              </button>
            {/each}

            <!-- Ajouter un profil -->
            <button type="button" onclick={switchToCreate}
                    class="tuile ajout group flex flex-col items-center gap-4.5 cursor-pointer outline-none">
              <span class="size-33 sm:size-44 rounded-[28px] sm:rounded-[36px] flex items-center justify-center transition-colors
                           border-[1.5px] border-dashed border-(--rg-bd2) dark:border-white/14 bg-black/[0.02] dark:bg-white/3
                           group-hover:bg-(--rg-s2) dark:group-hover:bg-white/6 group-hover:border-(--rg-mu2) dark:group-hover:border-white/22">
                <span class="size-15 rounded-full flex items-center justify-center transition-colors
                             bg-(--rg-s2) dark:bg-white/7 text-(--rg-tx2) group-hover:text-(--rg-tx) dark:group-hover:bg-white/12">
                  <Icon icon="lucide:plus" width="26" />
                </span>
              </span>
              <span class="min-h-14 text-lg font-semibold text-(--rg-mu) group-hover:text-(--rg-tx2)">{$t("profil.add_profil")}</span>
            </button>
          </div>
        </main>

        <footer class="max-sm:hidden flex flex-wrap items-center justify-center gap-4.5 px-6 pb-8 text-[13px] text-(--rg-mu2)" aria-hidden="true">
          <span class="flex items-center gap-2"><kbd class="touche">←</kbd><kbd class="touche">→</kbd>{$t("profil.hint_choose")}</span>
          <span class="size-1 rounded-full bg-(--rg-bd2)"></span>
          <span class="flex items-center gap-2"><kbd class="touche">{$t("profil.key_enter")}</kbd>{$t("profil.hint_open")}</span>
        </footer>
      </div>
    {:else}
      <!-- Croix fixe, coin supérieur droit -->
      <button
        type="button"
        class="fixed top-6 right-6 z-10 w-11 h-11 rounded-full flex items-center justify-center
               bg-(--rg-carte) dark:bg-white/10 backdrop-blur-md border border-(--rg-bd) dark:border-white/10
               text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-white/20 transition-all duration-200 cursor-pointer"
        aria-label={$t("common.close")}
        onclick={close}
      >
        <Icon icon="material-symbols:close-rounded" width="22" />
      </button>
      <div class="relative min-h-full flex items-center justify-center px-4 py-16">
      <!-- Fiche : création ou modification. Aperçu à gauche, nom, avatar et couleur à droite. -->
      <form class="w-full max-w-226 md:min-h-165 flex max-md:flex-col overflow-hidden rounded-[26px] border border-(--rg-bd) bg-(--rg-carte)
                   shadow-[0_60px_120px_-30px_rgba(0,0,0,0.9),0_24px_48px_-16px_rgba(0,0,0,0.6)]"
            onsubmit={submit} novalidate in:scale={{ duration: motion(200), start: 0.97 }}>

        <!-- Volet gauche : l'aperçu -->
        <aside class="md:w-88 shrink-0 flex flex-col p-5 md:pr-7 md:pb-7 border-(--rg-bd) max-md:border-b md:border-r bg-(--rg-creux) transition-[background] duration-300"
               style="background-image: radial-gradient(300px circle at 50% 44%, {color}38, transparent 72%);">
          <button type="button" onclick={back}
                  class="self-start h-11 pl-2.5 pr-3.5 rounded-xl flex items-center gap-1.5 text-sm font-semibold cursor-pointer transition-colors
                         text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-white/6">
            <Icon icon="material-symbols:chevron-left-rounded" width="20" />{$t("profil.back")}
          </button>

          <div class="flex-1 flex flex-col items-center justify-center gap-5.5 py-6 md:pl-2">
            <span class="relative size-33 md:size-44 rounded-[28px] md:rounded-[36px] overflow-hidden flex items-center justify-center text-white transition-[background,box-shadow] duration-200"
                  style="background: {color}; box-shadow: 0 0 0 1px rgba(255,255,255,0.12) inset, 0 24px 60px -16px {glow};" aria-hidden="true">
              {#if imageFiche}
                <img src={imageFiche} alt="" class="absolute inset-0 w-full h-full object-cover" draggable="false" />
              {:else if icone}
                <ProfilIcon id={icone} class="size-16 md:size-21" trait={1.5} />
              {:else}
                <span class="text-[64px] md:text-[84px] leading-none font-extrabold tracking-[-0.04em]">{initiale}</span>
              {/if}
            </span>

            <div class="flex flex-col items-center gap-2 min-w-0 max-w-full">
              <span class="max-w-70 truncate text-xl font-bold tracking-[-0.01em] text-(--rg-tx)">{name.trim() || $t("profil.fallback_name")}</span>
              {#if roleFiche === "admin"}
                <span class="h-6 pl-2 pr-2.5 rounded-full flex items-center gap-1.5 text-xs font-semibold border border-amber-400/30 bg-amber-500/12 text-amber-700 dark:text-amber-300">
                  <Icon icon="lucide:crown" width="13" />{$t("profil.admin")}
                </span>
              {/if}
            </div>

            <!-- Image : choisie sur l'appareil (JPEG, PNG, WebP ou GIF, 5 Mo au plus) -->
            <div class="flex flex-wrap justify-center gap-2">
              <input bind:this={input} type="file" accept="image/jpeg,image/png,image/webp,image/gif" class="hidden" onchange={chooseAvatar} />
              <button type="button" onclick={() => input?.click()} disabled={isSubmitting}
                      class="h-10.5 pl-3 pr-4 rounded-xl flex items-center gap-2 text-[13.5px] font-semibold cursor-pointer transition-colors
                             border border-(--rg-bd) bg-(--rg-s2) dark:bg-white/5 text-(--rg-tx) hover:bg-(--rg-hover) dark:hover:bg-white/9 disabled:opacity-60">
                <Icon icon="lucide:upload" width="17" />
                {imageFiche ? $t("profil.avatar_change") : $t("profil.avatar_choose")}
              </button>
              {#if imageFiche}
                <button type="button" onclick={removeAvatar} disabled={isSubmitting}
                        class="h-10.5 px-3 rounded-xl text-[13.5px] font-semibold cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-white/6">
                  {$t("profil.avatar_remove")}
                </button>
              {/if}
            </div>
          </div>
        </aside>

        <!-- Volet droit : le formulaire -->
        <div class="flex-1 min-w-0 flex flex-col">
          <div class="flex items-center gap-4 px-5 md:px-8 pt-6 pb-5.5 border-b border-(--rg-bd)">
            <span class="size-12 shrink-0 rounded-[14px] flex items-center justify-center border border-(--rg-gbd) bg-(--rg-gbg) text-(--rg-g)">
              <Icon icon={mode === "create" ? "lucide:user-round-plus" : "lucide:user-round-pen"} width="24" />
            </span>
            <div class="min-w-0">
              <h2 class="text-[22px] leading-7 font-bold tracking-[-0.02em] text-(--rg-tx)">{mode === "create" ? $t("profil.new_profil") : $t("profil.edit_profil")}</h2>
              <p class="mt-0.5 text-sm text-(--rg-mu)">{mode === "create" ? $t("profil.create_desc") : $t("profil.edit_desc")}</p>
            </div>
          </div>

          <div class="flex-1 flex flex-col gap-6 px-5 md:px-8 py-6">
            <div class="flex flex-col gap-2.5">
              <label for="profil_name" class="text-[13px] font-medium text-(--rg-tx2)">{$t("profil.name_label")}</label>
              <input
                id="profil_name"
                type="text"
                maxlength="64"
                autocomplete="off"
                spellcheck="false"
                class="w-full h-13 px-4 rounded-[14px] text-[15px] font-medium outline-none transition-[border-color,box-shadow] duration-150
                       bg-(--rg-champ) dark:bg-black/40 border text-(--rg-tx) placeholder:text-(--rg-mu2) shadow-[inset_0_2px_4px_rgba(0,0,0,0.25)]
                       {errorName ? 'border-red-400/80' : 'border-(--rg-bd) focus:border-(--rg-g) focus:shadow-[0_0_0_4px_color-mix(in_oklab,var(--rg-g)_16%,transparent)]'}"
                placeholder={$t("profil.name_placeholder")}
                aria-invalid={errorName ? "true" : undefined}
                bind:value={name}
                oninput={() => (errorName = null)}
                disabled={isSubmitting}
              />
              {#if errorName}
                <p class="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-400/90" role="alert">
                  <Icon icon="material-symbols:error-outline-rounded" width="14" class="shrink-0" />{errorName}
                </p>
              {/if}
            </div>

            <div class="flex flex-col gap-2.5">
              <span id="profil_avatar_label" class="text-[13px] font-medium text-(--rg-tx2)">{$t("profil.avatar_label")}</span>
              <div class="grid grid-cols-4 md:grid-cols-6 gap-2.5" role="group" aria-labelledby="profil_avatar_label">
                {#each [null, ...PROFIL_ICON_IDS] as id (id ?? "initiale")}
                  {@const choisi = !imageFiche && icone === id}
                  <button type="button" onclick={() => chooseIcon(id)} aria-pressed={choisi}
                          aria-label={id ? $t(`profil.icon_${id}`) : $t("profil.avatar_initial")} title={id ? $t(`profil.icon_${id}`) : $t("profil.avatar_initial")}
                          class="h-16 rounded-2xl flex items-center justify-center cursor-pointer border transition-[background,border-color,color,box-shadow] duration-150
                                 {choisi ? 'text-white' : 'bg-(--rg-s2) dark:bg-white/4 border-(--rg-bd) text-(--rg-tx2) hover:border-(--rg-bd2) hover:text-(--rg-tx)'}"
                          style={choisi ? `background: ${color}; border-color: ${color}; box-shadow: 0 10px 24px -10px ${glow};` : ""}>
                    {#if id}
                      <ProfilIcon {id} class="size-6.5" />
                    {:else}
                      <span class="text-2xl leading-none font-extrabold tracking-[-0.03em]">{initiale}</span>
                    {/if}
                  </button>
                {/each}
              </div>
            </div>

            <div class="flex flex-col gap-2.5">
              <span id="profil_color_label" class="text-[13px] font-medium text-(--rg-tx2)">{$t("profil.color_label")}</span>
              <div class="flex flex-wrap gap-3" role="group" aria-labelledby="profil_color_label">
                {#each couleurs as c (c)}
                  <button
                    type="button"
                    class="size-9 rounded-full flex items-center justify-center text-white cursor-pointer transition-[transform,box-shadow] duration-150 hover:scale-108"
                    style="background: {c}; {color === c ? `box-shadow: 0 0 0 3px var(--rg-carte), 0 0 0 5px ${c};` : ''}"
                    aria-label={$t("forms.color_aria", { color: c })}
                    aria-pressed={color === c}
                    onclick={() => (color = c)}
                  >
                    {#if color === c}<Icon icon="material-symbols:check-rounded" width="18" />{/if}
                  </button>
                {/each}
              </div>
            </div>

            {#if showDeleteConfirm}
              <div class="rounded-xl border border-red-500/15 bg-red-500/5 p-4 space-y-3">
                <div class="flex items-start gap-2.5">
                  <Icon icon="material-symbols:warning-outline-rounded" width="16" class="text-red-600 dark:text-red-400 shrink-0 mt-0.5" />
                  <p class="text-[12px] text-red-700/80 dark:text-red-300/70 leading-relaxed">
                    {avertissement[0]}<strong class="text-red-700 dark:text-red-300">{motSuppression}</strong>{avertissement[1]}
                  </p>
                </div>
                <input
                  type="text"
                  class="w-full rounded-lg px-3.5 py-2 text-xs bg-(--rg-champ) dark:bg-black/20 border border-red-500/20 text-(--rg-tx) placeholder:text-(--rg-mu2)
                         outline-none focus:border-red-400/40 focus:ring-1 focus:ring-red-400/15 transition-all duration-200"
                  placeholder={$t("profil.delete_placeholder", { word: motSuppression })}
                  aria-label={$t("profil.delete_placeholder", { word: motSuppression })}
                  bind:value={deleteConfirmText}
                />
                <div class="flex items-center gap-2">
                  <button
                    type="button"
                    class="flex-1 py-2 rounded-lg text-xs font-semibold cursor-pointer transition-all duration-200
                           {deleteConfirmText.toLowerCase().trim() === motSuppression
                             ? 'bg-red-500 text-white hover:bg-red-600 active:scale-97'
                             : 'bg-(--rg-s2) text-(--rg-mu2) dark:bg-white/4 dark:text-white/15 cursor-not-allowed'}"
                    disabled={deleteConfirmText.toLowerCase().trim() !== motSuppression || isSubmitting}
                    onclick={handleDelete}
                  >
                    {$t("profil.delete_forever")}
                  </button>
                  <button type="button" onclick={() => { showDeleteConfirm = false; deleteConfirmText = ""; }}
                          class="px-4 py-2 rounded-lg text-xs text-(--rg-mu) hover:text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-white/5 transition-all duration-200 cursor-pointer">
                    {$t("common.cancel")}
                  </button>
                </div>
              </div>
            {/if}
          </div>

          <div class="flex items-center gap-2.5 px-5 md:px-8 pt-4.5 pb-5.5 border-t border-(--rg-bd) bg-black/[0.03] dark:bg-black/18">
            {#if supprimable && !showDeleteConfirm}
              <button type="button" onclick={() => (showDeleteConfirm = true)} disabled={isSubmitting}
                      class="h-12 px-3 -ml-3 rounded-[14px] flex items-center gap-1.5 text-sm font-semibold cursor-pointer transition-colors
                             text-red-600/70 hover:text-red-600 hover:bg-red-500/8 dark:text-red-400/60 dark:hover:text-red-400">
                <Icon icon="material-symbols:delete-outline-rounded" width="18" />{$t("common.delete")}
              </button>
            {/if}
            <span class="flex-1"></span>
            <button type="button" onclick={back} disabled={isSubmitting}
                    class="h-12 px-4.5 rounded-[14px] text-[15px] font-semibold cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-white/6 disabled:opacity-50">
              {$t("common.cancel")}
            </button>
            <button type="submit" disabled={isSubmitting}
                    class="h-12 pl-4 pr-5 rounded-[14px] flex items-center gap-2.25 text-[15px] font-semibold cursor-pointer transition-[filter]
                           bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 disabled:opacity-60 disabled:cursor-wait
                           shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_14px_32px_-10px_color-mix(in_oklab,var(--rg-g)_65%,transparent)]">
              {#if isSubmitting}
                <Icon icon="material-symbols:progress-activity" width="18" class="animate-spin" />
                {mode === "create" ? $t("forms.creating") : $t("forms.saving")}
              {:else}
                <Icon icon={mode === "create" ? "material-symbols:add-rounded" : "material-symbols:check-rounded"} width="19" />
                {mode === "create" ? $t("profil.create") : $t("profil.save")}
              {/if}
            </button>
          </div>
        </div>
      </form>
      </div>
    {/if}
  </div>
{/if}

<style>
  .tuile { transition: transform 200ms ease; }
  .tuile:hover, .tuile:focus-visible { transform: translateY(-6px); }
  .visage {
    box-shadow: 0 20px 50px -14px var(--lueur);
    transition: box-shadow 200ms ease;
  }
  .tuile:hover .visage, .tuile:focus-visible .visage {
    box-shadow: 0 0 0 2px var(--rg-carte), 0 0 0 4px color-mix(in oklab, var(--rg-g) 90%, transparent), 0 24px 60px -12px var(--lueur);
  }
  .touche {
    min-width: 26px; height: 26px; padding: 0 7px; border-radius: 7px;
    display: inline-flex; align-items: center; justify-content: center;
    font: 600 13px/1 inherit; color: var(--rg-tx2);
    background: color-mix(in oklab, var(--rg-tx) 6%, transparent);
    border: 1px solid color-mix(in oklab, var(--rg-tx) 10%, transparent);
  }
  @media (prefers-reduced-motion: reduce) {
    .tuile, .visage { transition: none; }
    .tuile:hover, .tuile:focus-visible { transform: none; }
  }
</style>
