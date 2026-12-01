<script lang="ts">
    import { t, lang } from "$lib/i18n/i18n";
    import { parseServerDate } from "$lib/utils/date";
    import Icon from "@iconify/svelte";

    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import AppPairing from "$lib/components/settings/AppPairing.svelte";
    import { sendJson } from "$lib/api/json";
    import { sendOrToast } from "$lib/api/notify";
    import { activeProfil } from "$lib/stores/profil/profil.store";

    // Applications compatibles Subsonic (DSub, Symfonium, play:Sub…) pour le profil actif.
    type Access = { login: string; created_at: string; last_used_at: string | null };

    let access = $state<Access | null>(null);
    let password = $state<string | null>(null);
    let notice = $state<string | null>(null);
    let busy = $state(false);

    const server = typeof window !== "undefined" ? window.location.origin : "";

    // Adresse et identifiant à recopier dans l'application
    let copie = $state<"server" | "login" | null>(null);
    async function copier(quoi: "server" | "login", texte: string) {
        try {
            await navigator.clipboard.writeText(texte);
            copie = quoi;
            setTimeout(() => (copie = null), 1500);
        } catch {
            // presse-papiers refusé : le texte reste affiché
        }
    }

    async function load() {
        const { result } = await sendJson<Access | null>("/api/account/subsonic");
        access = result?.data ?? null;
    }

    async function generate() {
        if (access && !confirm($t("msg.un_nouveau_mot_de_passe_remplace_l_ancie"))) return;
        busy = true;
        const { result, error } = await sendJson<{ login: string; password: string }>("/api/account/subsonic", "POST");
        busy = false;
        notice = error;
        password = result?.data?.password ?? null;
        await load();
    }

    async function revoke() {
        if (!confirm($t("msg.deconnecter_toutes_les_applications_de_c"))) return;
        await sendOrToast("/api/account/subsonic", "DELETE");
        password = null;
        await load();
    }

    // Changer de profil : son propre accès
    $effect(() => {
        if ($activeProfil !== undefined) {
            password = null;
            load();
        }
    });
</script>

<!-- Applications RustMusic : appairage par QR code ou code court -->
<AppPairing />

<!-- Applications compatibles Subsonic : identifiant et mot de passe d'application -->
<OptionGroup foldKey="server.apps" title={$t("server.subsonic_apps")} hint={$t("ui.ecoutez_ce_profil_depuis_une_application")}>
    {#if access}
        <OptionItem title={$t("servers.dlna_root")} value={server} keywords="adresse serveur subsonic">
            <GhostButton icon={copie === "server" ? "material-symbols:check-rounded" : "material-symbols:content-copy-outline-rounded"}
                         label={copie === "server" ? $t("settings.dlna_copied") : $t("settings.dlna_copy_url")} onclick={() => copier("server", server)} />
        </OptionItem>
        <OptionItem title={$t("servers.username")} value={access.login} keywords="identifiant login">
            <GhostButton icon={copie === "login" ? "material-symbols:check-rounded" : "material-symbols:content-copy-outline-rounded"}
                         label={copie === "login" ? $t("settings.dlna_copied") : $t("server.settings_copy")} onclick={() => copier("login", access?.login ?? "")} />
        </OptionItem>
        <OptionItem title={$t("servers.password")} desc={password ? $t("ui.notez_le_maintenant_il_ne_sera_plus_affi") : undefined} keywords="mot de passe">
            {#if password}
                <span class="font-mono text-sm px-2.5 py-1 rounded-lg bg-(--rg-gbg) text-(--rg-gtx) select-all">{password}</span>
            {:else}
                <span class="text-(--rg-mu) tracking-widest">••••••••</span>
            {/if}
        </OptionItem>
        <OptionItem title={$t("ui.derniere_utilisation")}
                    desc={access.last_used_at ? (parseServerDate(access.last_used_at)?.toLocaleString($lang) ?? access.last_used_at) : $t("server.settings_never")} keywords="utilisation" />
        <OptionBlock keywords="mot de passe déconnecter" class="flex flex-wrap justify-end gap-2 px-5 py-4">
            <GhostButton icon="material-symbols:key-outline-rounded" label={$t("ui.nouveau_mot_de_passe")} busy={busy} onclick={generate} />
            <GhostButton icon="material-symbols:link-off-rounded" label={$t("ui.deconnecter_les_applications")} danger onclick={revoke} />
        </OptionBlock>
    {:else}
        <OptionItem title={$t("ui.creer_un_acces")} desc={$t("server.settings_apps_none")} keywords="subsonic dsub symfonium accès">
            <SettingsButton icon="material-symbols:smartphone-outline" label={$t("ui.creer_un_acces")} busy={busy} onclick={generate} />
        </OptionItem>
    {/if}
    <OptionBlock keywords="subsonic dsub symfonium play:sub" class="flex gap-3.5 px-5 py-4 leading-[1.25]">
        <Icon icon="material-symbols:info-outline-rounded" width="20" class="shrink-0 mt-px text-(--rg-mu)" />
        <p class="text-[13px] text-(--rg-mu) text-pretty">{$t("ui.dans_l_application_choisissez_un_serveur")}</p>
    </OptionBlock>
    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>
