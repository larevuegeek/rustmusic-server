<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { invalidateAll } from "$app/navigation";

    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
    import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import Badge from "$lib/components/ui/text/Badge.svelte";
    import SettingsField from "$lib/components/settings/SettingsField.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { sendJson } from "$lib/api/json";
    import { formatDateTime } from "$lib/utils/date";
    import type { UserAdminData } from "$lib/types/response/admin";

    let { data } = $props();

    const selfId = $derived(data.me.user.id);

    // ─── Création ───
    let create = $state({ username: "", email: "", password: "", role: "user" });
    let createErrors = $state<Record<string, string>>({});
    let createNotice = $state<{ error: string | null; success: string | null }>({ error: null, success: null });
    let creating = $state(false);

    async function createUser(event: SubmitEvent) {
        event.preventDefault();
        createErrors = {};
        creating = true;

        const { result, error } = await sendJson<string>("/api/admin/users", "POST", create);
        creating = false;

        if (error || !result) {
            createNotice = { error, success: null };
            return;
        }

        if (!result.valid) {
            createErrors = result.errors;
            createNotice = { error: null, success: null };
            return;
        }

        createNotice = {
            error: null,
            success: create.password
                ? $t("msg.compte_cree_p0_changera_son_mot_de_passe", { p0: create.username })
                : $t("msg.compte_cree_une_invitation_est_partie_a", { p0: create.email }),
        };
        create = { username: "", email: "", password: "", role: "user" };
        await invalidateAll();
    }

    // ─── Édition ───
    let editing = $state<UserAdminData | null>(null);
    let form = $state({ display_name: "", email: "", role: "user", is_active: true });
    let errors = $state<Record<string, string>>({});
    let notice = $state<{ error: string | null; success: string | null }>({ error: null, success: null });
    let saving = $state(false);

    function edit(user: UserAdminData) {
        editing = user;
        form = {
            display_name: user.display_name ?? "",
            email: user.email ?? "",
            role: user.role ?? "user",
            is_active: user.is_active,
        };
        errors = {};
    }

    async function save(event: SubmitEvent) {
        event.preventDefault();

        if (!editing) {
            return;
        }

        errors = {};
        saving = true;

        const { result, error } = await sendJson<boolean>(`/api/admin/users/${editing.id}`, "PUT", form);
        saving = false;

        if (error || !result) {
            notice = { error, success: null };
            return;
        }

        if (!result.valid) {
            errors = result.errors;
            return;
        }

        editing = null;
        notice = { error: null, success: $t("msg.compte_enregistre") };
        await invalidateAll();
    }

    async function remove(user: UserAdminData) {
        if (!confirm($t("msg.supprimer_le_compte_p0_ses_sessions_sont", { p0: user.username }))) {
            return;
        }

        const { result, error } = await sendJson<boolean>(`/api/admin/users/${user.id}`, "DELETE");

        if (error || !result?.valid) {
            notice = { error: error ?? result?.errors.user ?? $t("msg.ce_compte_n_a_pas_pu_etre_supprime"), success: null };
            return;
        }

        await invalidateAll();
    }

    async function invite(user: UserAdminData) {
        const { result, error } = await sendJson<boolean>(`/api/admin/users/${user.id}/invite`, "POST");

        notice = error || !result?.valid
            ? { error: error ?? result?.errors.email ?? $t("msg.l_invitation_n_a_pas_pu_partir"), success: null }
            : { error: null, success: $t("msg.invitation_renvoyee_a_p0", { p0: user.email ?? "" }) };
    }

    const iconBtn = "w-8 h-8 shrink-0 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)";
</script>

<!-- ─── Les comptes du serveur ─── -->
<OptionGroup foldKey="server.users_list" title={$t("ui.utilisateurs")} hint={$t("ui.les_comptes_qui_peuvent_se_connecter_a_c")}>
    {#each data.users as user (user.id)}
        <OptionItem
            title="{user.display_name ?? user.username}{user.display_name ? ` · ${user.username}` : ''}"
            desc={$t("server.settings_user_meta", { email: user.email ?? $t("msg.sans_email"), date: formatDateTime(user.last_login_at) })}
            keywords="utilisateur {user.username} {user.email ?? ''}"
        >
            {#snippet lead()}
                <span class="w-10 h-10 shrink-0 rounded-full flex items-center justify-center {user.role === 'admin' ? 'bg-(--rg-gbg) text-(--rg-gtx)' : 'bg-(--rg-s2) text-(--rg-mu)'}">
                    <Icon icon={user.role === "admin" ? "material-symbols:shield-person-outline-rounded" : "material-symbols:person-outline-rounded"} width="20" />
                </span>
            {/snippet}
            <span class="flex flex-wrap justify-end gap-1">
                {#if user.role === "admin"}<Badge tone="green">{$t("profil.admin")}</Badge>{/if}
                {#if !user.is_active}<Badge tone="neutral">{$t("settings.dmabuf_off")}</Badge>{/if}
                {#if user.must_change_password}<Badge tone="amber">{$t("ui.mot_de_passe_provisoire")}</Badge>{/if}
            </span>
            {#if !user.last_login_at && user.email}
                <button type="button" class={iconBtn} title={$t("ui.renvoyer_l_invitation")} aria-label={$t("ui.renvoyer_l_invitation")} onclick={() => invite(user)}>
                    <Icon icon="material-symbols:send-outline-rounded" width="18" />
                </button>
            {/if}
            <button type="button" class={iconBtn} title={$t("playlist.edit")} aria-label={$t("playlist.edit")} onclick={() => edit(user)}>
                <Icon icon="material-symbols:edit-outline-rounded" width="18" />
            </button>
            {#if user.id !== selfId}
                <button type="button" class="{iconBtn} hover:text-red-600! dark:hover:text-red-400!" title={$t("common.delete")} aria-label={$t("common.delete")} onclick={() => remove(user)}>
                    <Icon icon="material-symbols:delete-outline-rounded" width="18" />
                </button>
            {/if}
        </OptionItem>
    {/each}
    {#if notice.error || notice.success}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice.error} success={notice.success} /></OptionBlock>
    {/if}
</OptionGroup>

{#if editing}
    <!-- ─── Le compte qu'on modifie ─── -->
    <OptionGroup foldKey="server.users_edit" title={$t("server.settings_user_edit", { name: editing.username })}>
        <OptionBlock keywords={editing.username} class="p-5">
            <form class="flex flex-col gap-4" onsubmit={save} novalidate>
                <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                    <SettingsField label={$t("ui.nom_affiche")} name="edit_display_name" bind:value={form.display_name} error={errors.display_name} />
                    <SettingsField label={$t("ui.email")} name="edit_email" type="email" required bind:value={form.email} error={errors.email} />
                </div>
                <div class="flex flex-wrap items-center gap-4">
                    <SegmentedControl
                        value={form.role}
                        label={$t("ui.role")}
                        options={[{ value: "user", label: $t("profil.user") }, { value: "admin", label: $t("profil.admin") }]}
                        onchange={(v) => (form.role = v)}
                    />
                    <span class="flex items-center gap-2.5 text-[13px] font-semibold text-(--rg-tx2)">
                        <ToggleSwitch checked={form.is_active} label={$t("ui.compte_actif")} onclick={() => (form.is_active = !form.is_active)} />
                        {$t("ui.compte_actif")}
                    </span>
                </div>
                {#if errors.role}<p class="text-xs text-red-600 dark:text-red-400">{errors.role}</p>{/if}
                <div class="flex justify-end gap-2">
                    <GhostButton label={$t("batch.cancel")} onclick={() => (editing = null)} />
                    <SettingsButton type="submit" label={$t("ui.enregistrer")} icon="material-symbols:check-rounded" busy={saving} />
                </div>
            </form>
        </OptionBlock>
    </OptionGroup>
{/if}

<!-- ─── Nouveau compte : sans mot de passe, une invitation part par e-mail ─── -->
<OptionGroup foldKey="server.users_create" title={$t("ui.nouveau_compte")} hint={$t("ui.sans_mot_de_passe_la_personne_recoit_une")}>
    <OptionBlock keywords="{$t('ui.nouveau_compte')} invitation créer" class="p-5">
        <form class="flex flex-col gap-4" onsubmit={createUser} novalidate>
            <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4">
                <SettingsField label={$t("ui.nom_d_utilisateur")} name="username" required bind:value={create.username} error={createErrors.username} />
                <SettingsField label={$t("ui.email")} name="email" type="email" required bind:value={create.email} error={createErrors.email} />
            </div>
            <div class="grid grid-cols-2 max-sm:grid-cols-1 gap-4 items-start">
                <SettingsField label={$t("ui.mot_de_passe_provisoire")} name="password" type="password" autocomplete="new-password"
                               hint={$t("msg.facultatif_vide_invitation_par_email")} bind:value={create.password} error={createErrors.password} />
                <div class="flex flex-col gap-1.5">
                    <span class="px-0.5 text-[12px] font-bold uppercase tracking-[0.08em] text-(--rg-mu)">{$t("ui.role")}</span>
                    <SegmentedControl
                        class="self-start"
                        value={create.role}
                        label={$t("ui.role")}
                        options={[{ value: "user", label: $t("profil.user") }, { value: "admin", label: $t("profil.admin") }]}
                        onchange={(v) => (create.role = v)}
                    />
                </div>
            </div>
            <div class="flex items-center justify-between gap-3 flex-wrap">
                <SettingsNotice error={createNotice.error} success={createNotice.success} />
                <span class="ml-auto"><SettingsButton type="submit" label={$t("ui.creer_le_compte")} icon="material-symbols:person-add-outline-rounded" busy={creating} /></span>
            </div>
        </form>
    </OptionBlock>
</OptionGroup>
