<script lang="ts">
    import ProfilIcon from "$lib/components/profil/ProfilIcon.svelte";
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { invalidateAll } from "$app/navigation";

    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import Badge from "$lib/components/ui/text/Badge.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { profilPopinStore } from "$lib/stores/profil/profilPopin.store";
    import { apiFetch } from "$lib/api/http";
    import { sendJson } from "$lib/api/json";
    import { activeProfil } from "$lib/stores/profil/profil.store";
    import type { ProfilData } from "$lib/types/response/account";

    let { data } = $props();

    const COLORS = ["#22c55e", "#3b82f6", "#a855f7", "#ec4899", "#f97316", "#eab308", "#14b8a6", "#ef4444"];

    // Profil actif de cet appareil : le choisi, sinon le premier du compte
    const activeId = $derived($activeProfil ?? data.me.profils[0]?.id ?? null);

    // ─── Formulaire (création ou édition) ───
    let editing = $state<ProfilData | null>(null);
    let form = $state({ name: "", color: COLORS[0] });
    let errors = $state<Record<string, string>>({});
    let notice = $state<string | null>(null);
    let saving = $state(false);

    function edit(profil: ProfilData | null) {
        editing = profil;
        form = { name: profil?.name ?? "", color: profil?.color ?? COLORS[0] };
        errors = {};
    }

    async function save(event: SubmitEvent) {
        event.preventDefault();
        errors = {};
        notice = null;
        saving = true;

        const { result, error } = editing
            ? await sendJson<boolean>(`/api/account/profils/${editing.id}`, "PUT", form)
            : await sendJson<number>("/api/account/profils", "POST", form);
        saving = false;

        if (error || !result) {
            notice = error;
            return;
        }

        if (!result.valid) {
            errors = result.errors;
            return;
        }

        edit(null);
        await invalidateAll();
    }

    async function remove(profil: ProfilData) {
        if (!confirm($t("msg.supprimer_le_profil_p0_ses_bibliotheques", { p0: profil.name }))) {
            return;
        }

        notice = null;
        const { result, error } = await sendJson<boolean>(`/api/account/profils/${profil.id}`, "DELETE");

        if (error || !result?.valid) {
            notice = error ?? result?.errors.profil ?? $t("msg.ce_profil_n_a_pas_pu_etre_supprime");
            return;
        }

        if ($activeProfil === profil.id) {
            activeProfil.set(null);
        }

        await invalidateAll();
    }

    async function uploadAvatar(profil: ProfilData, event: Event) {
        const input = event.currentTarget as HTMLInputElement;
        const file = input.files?.[0];
        input.value = "";

        if (!file) {
            return;
        }

        notice = null;
        const body = new FormData();
        body.append("avatar", file);

        try {
            const res = await apiFetch(`/api/account/profils/${profil.id}/avatar`, { method: "POST", body });

            if (!res.ok) {
                notice = $t("msg.image_refusee_jpeg_png_webp_ou_gif_5_mo");
                return;
            }
        } catch {
            notice = $t("msg.impossible_de_contacter_le_serveur");
            return;
        }

        await invalidateAll();
    }

    const iconBtn = "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)";

    function select(profil: ProfilData) {
        activeProfil.set(profil.id);
        invalidateAll();
    }
</script>

<!-- ─── Les profils du compte ─── -->
<OptionGroup foldKey="server.profiles_list" title={$t("ui.profils")} hint={$t("ui.chaque_profil_a_ses_bibliotheques_ses_pl")}>
    {#snippet action()}
        <GhostButton icon="material-symbols:group-outline-rounded" label={$t("profil.who_listens")} onclick={() => profilPopinStore.open()} />
    {/snippet}
    {#each data.me.profils as profil (profil.id)}
        {@const actif = profil.id === activeId}
        <OptionItem title={profil.name} desc={actif ? $t("ui.profil_actif_sur_cet_appareil") : undefined} keywords="profil {profil.name}">
            {#snippet lead()}
                <!-- L'avatar est le bouton d'envoi d'une image. -->
                <label class="relative w-11 h-11 shrink-0 rounded-full overflow-hidden cursor-pointer group" title={$t("ui.changer_l_avatar")}>
                    {#if profil.avatar}
                        <img src="/api/account/profils/{profil.id}/avatar?v={profil.avatar}" alt="" class="w-full h-full object-cover" />
                    {:else}
                        <span class="w-full h-full flex items-center justify-center text-white font-semibold" style="background: {profil.color};">
                            {#if profil.icon}<ProfilIcon id={profil.icon} class="w-[55%] h-[55%]" trait={2} />{:else}{profil.name.charAt(0).toUpperCase()}{/if}
                        </span>
                    {/if}
                    <span class="absolute inset-0 hidden group-hover:flex items-center justify-center bg-black/45 text-white">
                        <Icon icon="material-symbols:photo-camera-outline-rounded" width="16" />
                    </span>
                    <input type="file" accept="image/*" class="hidden" onchange={(e) => uploadAvatar(profil, e)} />
                </label>
            {/snippet}
            {#if actif}
                <Badge tone="green">{$t("server.settings_profile_active")}</Badge>
            {:else}
                <GhostButton icon="material-symbols:check-rounded" label={$t("settings.audio_devices_select_short")} onclick={() => select(profil)} />
            {/if}
            <button type="button" class={iconBtn} title={$t("playlist.edit")} aria-label={$t("playlist.edit")} onclick={() => edit(profil)}>
                <Icon icon="material-symbols:edit-outline-rounded" width="18" />
            </button>
            <button type="button" class="{iconBtn} hover:text-red-600! dark:hover:text-red-400!" title={$t("common.delete")} aria-label={$t("common.delete")} onclick={() => remove(profil)}>
                <Icon icon="material-symbols:delete-outline-rounded" width="18" />
            </button>
        </OptionItem>
    {/each}
    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>

<!-- ─── Nouveau profil, ou celui qu'on modifie ─── -->
<OptionGroup foldKey="server.profiles_form" title={editing ? $t("server.settings_profile_edit", { name: editing.name }) : $t("msg.nouveau_profil")}>
    <OptionBlock keywords="{$t('msg.nouveau_profil')} {$t('forms.name')} {$t('smart.color')}" class="p-5">
        <form class="flex flex-col gap-4" onsubmit={save} novalidate>
            <SettingsField label={$t("forms.name")} name="name" required bind:value={form.name} error={errors.name} />
            <div class="flex flex-col gap-1.5">
                <span class="px-0.5 text-[12px] font-bold uppercase tracking-[0.08em] text-(--rg-mu)">{$t("smart.color")}</span>
                <div class="flex flex-wrap gap-2" role="radiogroup" aria-label={$t("smart.color")}>
                    {#each COLORS as color (color)}
                        <button
                            type="button"
                            role="radio"
                            aria-checked={form.color === color}
                            aria-label={color}
                            onclick={() => (form.color = color)}
                            class="w-8 h-8 rounded-full cursor-pointer transition-transform hover:scale-110
                                   {form.color === color ? 'ring-2 ring-offset-2 ring-(--rg-g) ring-offset-(--rg-carte)' : ''}"
                            style="background: {color};"
                        ></button>
                    {/each}
                </div>
                {#if errors.color}<p class="text-xs text-red-600 dark:text-red-400">{errors.color}</p>{/if}
            </div>
            <div class="flex justify-end gap-2">
                {#if editing}<GhostButton label={$t("batch.cancel")} onclick={() => edit(null)} />{/if}
                <SettingsButton type="submit" label={editing ? $t("msg.enregistrer") : $t("msg.creer_le_profil")} icon="material-symbols:check-rounded" busy={saving} />
            </div>
        </form>
    </OptionBlock>
</OptionGroup>
