<script lang="ts">
    // Garde des pages podcasts et radios : coupées sur le serveur (administrateur),
    // ou par ce profil (réglage « En ligne », comme dans la 0.4) ; sinon la page.
    import type { Snippet } from "svelte";
    import { page } from "$app/state";

    import { t } from "$lib/i18n/i18n";
    import PageState from "$lib/components/ui/layout/PageState.svelte";
    import { onlineFeatures } from "$lib/stores/online/online.store";
    import { settingsStore } from "$lib/stores/settings/settings.store";

    let { kind, children }: { kind: "podcasts" | "radios"; children: Snippet } = $props();

    // La section « En ligne » des réglages : celle du profil et celle du serveur s'y rejoignent.
    const REGLAGES = "/account/settings/online";

    $effect(() => {
        onlineFeatures.load();
    });

    const serveur = $derived($onlineFeatures[kind]);
    const profil = $derived($settingsStore[kind] === "true");
    const admin = $derived(page.data.me?.user.role === "admin");
    const icone = $derived(kind === "podcasts" ? "material-symbols:podcasts-rounded" : "material-symbols:radio-rounded");
</script>

{#if !serveur}
    <PageState
        icon={icone}
        message={$t(kind === "podcasts" ? "ui.les_podcasts_sont_desactives_sur_ce_serv" : "ui.les_radios_sont_desactivees_sur_ce_serve")}
        lien={admin ? { href: REGLAGES, label: $t("server.online_features") } : null}
    />
{:else if !profil}
    <PageState icon={icone} message={$t(`${kind}.disabled`)} lien={{ href: REGLAGES, label: $t(`${kind}.disabled_link`) }} />
{:else}
    {@render children()}
{/if}
