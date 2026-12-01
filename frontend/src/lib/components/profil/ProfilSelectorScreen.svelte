<script lang="ts">
  // « Qui écoute ? » en plein écran (ProfilSelectorPopin de la 0.4) : les profils du compte en
  // grandes vignettes ; un clic choisit celui de cet appareil (en-tête X-Profil-Id), « Modifier »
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

  // Palette de la 0.4 ; une couleur venue d'ailleurs (ancien profil) reste proposée en tête.
  const PALETTE = ["#22c55e", "#8b5cf6", "#0ea5e9", "#f59e0b", "#f43f5e", "#6366f1", "#84cc16", "#f97316", "#ec4899", "#14b8a6"];

  const me = $derived(page.data.me as MeData | undefined);
  const profils = $derived(me?.profils ?? []);
  const courant = $derived(profils.find((p) => p.id === $activeProfil) ?? profils[0] ?? null);

  let mode = $state<"select" | "create" | "edit">("select");
  let name = $state("");
  let color = $state(PALETTE[0]);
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
    editId = null;
    avatarActuel = null;
    resetImage();
    errorName = null;
  }

  function switchToEdit(p: ProfilData) {
    mode = "edit";
    name = p.name;
    color = p.color;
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
    const body = { name: name.trim(), color };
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

  function onKeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !$profilPopinStore) return;
    if (mode === "select") close();
    else back();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet vignette(src: string | null, nom: string, teinte: string, cls: string)}
  <span class="flex items-center justify-center overflow-hidden font-black text-white select-none {cls}" style="background: {teinte};">
    {#if src}
      <img {src} alt={$t("profil.avatar_alt")} class="w-full h-full object-cover" draggable="false" />
    {:else}
      {(nom.trim().charAt(0) || "?").toUpperCase()}
    {/if}
  </span>
{/snippet}

{#if $profilPopinStore}
  <div
    use:portal
    class="profil-ecran home-maquette fixed inset-0 z-100 overflow-y-auto scrollbar-app flex items-center justify-center px-4 py-16
           bg-[#f6f4ef]/97 dark:bg-black/95 backdrop-blur-md"
    role="dialog"
    aria-modal="true"
    aria-label={$t("profil.who_listens")}
    transition:fade={{ duration: motion(180) }}
  >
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

    {#if mode === "select"}
      <!-- Sélection du profil -->
      <div class="flex flex-col items-center gap-12" in:scale={{ duration: motion(200), start: 0.97 }}>
        <div class="text-center space-y-3">
          <h2 class="text-4xl font-bold text-(--rg-tx) tracking-tight">{$t("profil.who_listens")}</h2>
          <p class="text-sm text-(--rg-mu) max-w-md">{$t("profil.select_desc")}</p>
        </div>

        <div class="flex flex-wrap items-center justify-center gap-10">
          {#each profils as p (p.id)}
            {@const actif = courant?.id === p.id}
            <div class="group relative flex flex-col items-center gap-4">
              <button
                type="button"
                class="relative cursor-pointer transition-all duration-300 ease-out rounded-2xl overflow-hidden motion-reduce:transition-none
                       {actif
                         ? 'scale-110 ring-[3px] ring-(--rg-g) shadow-[0_0_40px_color-mix(in_oklab,var(--rg-g)_25%,transparent)]'
                         : 'hover:scale-108 hover:shadow-2xl ring-[3px] ring-transparent hover:ring-black/10 dark:hover:ring-white/20'}"
                aria-pressed={actif}
                onclick={() => selectProfile(p)}
              >
                {@render vignette(avatarUrl(p), p.name, p.color, "w-32 h-32 rounded-2xl text-5xl")}
              </button>

              <div class="flex flex-col items-center gap-1.5">
                <span class="text-sm font-medium text-(--rg-tx2) group-hover:text-(--rg-tx) transition-colors duration-200 text-center truncate w-32">{p.name}</span>
                {#if p.role === "admin"}
                  <span class="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-amber-500/12 text-amber-700 dark:text-amber-400">{$t("profil.admin_badge")}</span>
                {/if}
              </div>

              <button
                type="button"
                class="flex items-center gap-1.5 px-3 py-1 rounded-full cursor-pointer text-[11px] font-medium text-(--rg-mu2)
                       hover:text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-white/5 transition-all duration-200"
                onclick={() => switchToEdit(p)}
              >
                <Icon icon="material-symbols:edit-outline-rounded" width="13" />
                {$t("profil.modify_hover")}
              </button>
            </div>
          {/each}

          <!-- Ajouter -->
          <div class="flex flex-col items-center gap-4">
            <button
              type="button"
              class="w-32 h-32 rounded-2xl cursor-pointer border-[3px] border-dashed border-(--rg-bd2) dark:border-white/12
                     hover:border-(--rg-mu2) dark:hover:border-white/25 hover:bg-(--rg-s2) dark:hover:bg-white/5
                     flex items-center justify-center transition-all duration-300 ease-out hover:scale-105"
              aria-label={$t("profil.add_profil")}
              onclick={switchToCreate}
            >
              <Icon icon="material-symbols:add-rounded" width="40" class="text-(--rg-mu2)" />
            </button>
            <span class="text-sm font-medium text-(--rg-mu)">{$t("profil.add")}</span>
          </div>
        </div>
      </div>
    {:else}
      <!-- Fiche : création ou modification -->
      <form class="w-full max-w-lg" onsubmit={submit} novalidate in:scale={{ duration: motion(200), start: 0.97 }}>
        <div class="relative rounded-3xl border border-(--rg-bd) dark:border-white/8 bg-(--rg-carte) dark:bg-white/3 backdrop-blur-2xl
                    shadow-[0_8px_64px_rgba(0,0,0,0.12)] dark:shadow-[0_8px_64px_rgba(0,0,0,0.6)] overflow-hidden">
          <!-- Lueur de la couleur choisie -->
          <div class="absolute top-0 left-1/2 -translate-x-1/2 w-80 h-40 rounded-full blur-[80px] opacity-25 pointer-events-none transition-all duration-500"
               style="background: {color};"></div>

          <button
            type="button"
            class="absolute top-5 left-6 z-10 text-(--rg-mu) hover:text-(--rg-tx2) transition-all duration-200 cursor-pointer
                   flex items-center gap-1.5 text-xs font-medium hover:gap-2"
            onclick={back}
          >
            <Icon icon="material-symbols:chevron-left-rounded" width="18" />
            {$t("profil.back")}
          </button>

          <div class="relative flex flex-col items-center gap-5 pt-14 pb-8 px-8">
            <div class="relative">
              <div class="absolute inset-0 rounded-2xl blur-2xl opacity-40 scale-125 transition-all duration-500" style="background: {color};"></div>
              {@render vignette(imageFiche, name, color, "relative w-28 h-28 rounded-2xl text-5xl ring-2 ring-white/15 shadow-2xl")}
            </div>
            <!-- Image : choisie sur l'appareil (JPEG, PNG, WebP ou GIF, 5 Mo au plus) -->
            <div class="flex items-center gap-2">
              <input bind:this={input} type="file" accept="image/jpeg,image/png,image/webp,image/gif" class="hidden" onchange={chooseAvatar} />
              <button type="button" onclick={() => input?.click()} disabled={isSubmitting}
                      class="h-8 px-3 inline-flex items-center gap-1.5 rounded-lg border text-[13px] font-semibold cursor-pointer transition-colors
                             border-(--rg-bd) text-(--rg-tx2) hover:border-(--rg-bd2) hover:text-(--rg-tx) disabled:opacity-60">
                <Icon icon="material-symbols:add-photo-alternate-outline-rounded" width="17" />
                {imageFiche ? $t("profil.avatar_change") : $t("profil.avatar_choose")}
              </button>
              {#if imageFiche}
                <button type="button" onclick={removeAvatar} disabled={isSubmitting}
                        class="h-8 px-3 inline-flex items-center gap-1.5 rounded-lg text-[13px] font-semibold cursor-pointer text-(--rg-mu) hover:text-(--rg-tx)">
                  <Icon icon="material-symbols:close-rounded" width="17" />{$t("profil.avatar_remove")}
                </button>
              {/if}
            </div>

            <div class="text-center space-y-1">
              <h2 class="text-2xl font-bold text-(--rg-tx) tracking-tight">{mode === "create" ? $t("profil.new_profil") : $t("profil.edit_profil")}</h2>
              <p class="text-xs text-(--rg-mu)">{mode === "create" ? $t("profil.create_desc") : $t("profil.edit_desc")}</p>
            </div>
          </div>

          <div class="mx-8 h-px bg-linear-to-r from-transparent via-(--rg-bd) to-transparent"></div>

          <div class="px-10 max-sm:px-6 pb-10 pt-8 space-y-8">
            <div class="space-y-2">
              <label for="profil_name" class="block text-[11px] font-semibold uppercase tracking-widest text-(--rg-mu) mb-1">{$t("profil.name_label")}</label>
              <input
                id="profil_name"
                type="text"
                maxlength="128"
                class="w-full rounded-xl px-5 py-3.5 text-sm font-medium bg-(--rg-champ) dark:bg-white/6 border border-(--rg-bd) dark:border-white/8
                       text-(--rg-tx) placeholder:text-(--rg-mu2) outline-none transition-all duration-200
                       hover:border-(--rg-bd2) dark:hover:border-white/12 focus:border-(--rg-bd2) dark:focus:border-white/20 focus:ring-1
                       {errorName ? 'border-red-400/50 focus:ring-red-400/30' : 'focus:ring-(--rg-bd) dark:focus:ring-white/10'}"
                style={name ? `border-color: ${color}30; box-shadow: 0 0 0 1px ${color}20;` : ""}
                placeholder={$t("profil.name_placeholder")}
                bind:value={name}
                oninput={() => (errorName = null)}
                disabled={isSubmitting}
              />
              {#if errorName}
                <p class="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-400/90 pt-0.5" role="alert">
                  <Icon icon="material-symbols:error-outline-rounded" width="14" class="shrink-0" />{errorName}
                </p>
              {/if}
            </div>

            <div class="space-y-2">
              <span class="block text-[11px] font-semibold uppercase tracking-widest text-(--rg-mu) mb-4">{$t("profil.color_label")}</span>
              <div class="flex flex-wrap items-center gap-2.5">
                {#each couleurs as c (c)}
                  <button
                    type="button"
                    class="w-7 h-7 shrink-0 aspect-square rounded-full cursor-pointer transition-all duration-200
                           {color === c ? 'scale-110' : 'hover:scale-105 opacity-50 hover:opacity-100'}"
                    style="background: {c}; {color === c ? `box-shadow: 0 0 16px ${c}50, 0 0 0 2.5px rgba(0,0,0,0.4), 0 0 0 4.5px ${c}80;` : ''}"
                    aria-label={$t("forms.color_aria", { color: c })}
                    aria-pressed={color === c}
                    onclick={() => (color = c)}
                  ></button>
                {/each}
              </div>
            </div>

            <div class="h-px" style="background: linear-gradient(to right, transparent, {color}25, transparent);"></div>

            <div class="flex items-center justify-between gap-4 pt-1">
              <div>
                {#if supprimable}
                  {#if !showDeleteConfirm}
                    <button type="button" onclick={() => (showDeleteConfirm = true)} disabled={isSubmitting}
                            class="flex items-center gap-1.5 text-sm text-red-600/60 hover:text-red-600 dark:text-red-400/40 dark:hover:text-red-400 transition-colors cursor-pointer">
                      <Icon icon="material-symbols:delete-outline-rounded" width="16" />{$t("common.delete")}
                    </button>
                  {:else}
                    <span class="text-xs text-red-600/70 dark:text-red-400/60">{$t("profil.confirm_below")}</span>
                  {/if}
                {/if}
              </div>

              <div class="flex items-center gap-4">
                <button type="button" onclick={back} disabled={isSubmitting}
                        class="text-sm font-medium text-(--rg-mu) hover:text-(--rg-tx2) transition-colors cursor-pointer disabled:opacity-50">
                  {$t("common.cancel")}
                </button>
                <button
                  type="submit"
                  disabled={isSubmitting}
                  class="flex items-center gap-2 px-5 py-2 rounded-full text-sm font-semibold text-white transition-all duration-200 cursor-pointer
                         hover:brightness-110 hover:shadow-lg active:scale-95 disabled:opacity-50 disabled:cursor-not-allowed"
                  style="background: {color}; box-shadow: 0 4px 24px {color}40;"
                >
                  {#if isSubmitting}
                    <Icon icon="material-symbols:progress-activity" width="16" class="animate-spin" />
                    {mode === "create" ? $t("forms.creating") : $t("forms.saving")}
                  {:else}
                    <Icon icon={mode === "create" ? "material-symbols:add-rounded" : "material-symbols:check-rounded"} width="17" />
                    {mode === "create" ? $t("profil.create") : $t("profil.save")}
                  {/if}
                </button>
              </div>
            </div>

            {#if showDeleteConfirm}
              <div class="rounded-xl border border-red-500/15 bg-red-500/5 p-4 space-y-3">
                <div class="flex items-start gap-2.5">
                  <Icon icon="material-symbols:warning-outline-rounded" width="16" class="text-red-600 dark:text-red-400 shrink-0 mt-0.5" />
                  <p class="text-[11px] text-red-700/80 dark:text-red-300/70 leading-relaxed">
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
        </div>
      </form>
    {/if}
  </div>
{/if}
