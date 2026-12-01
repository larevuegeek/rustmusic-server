<script lang="ts">
    // Écoute en ligne dans la barre latérale : « Podcasts » (et les émissions favorites,
    // une ligne chacune), puis « Radios » avec le logo de la dernière station écoutée.
    import { page } from "$app/state";

    import { lang, t } from "$lib/i18n/i18n";
    import RadioLogo from "$lib/components/radio/RadioLogo.svelte";
    import { podcastStore } from "$lib/stores/podcast/podcast.store";
    import { radioStore } from "$lib/stores/radio/radio.store";
    import SidebarRow from "./SidebarRow.svelte";
    import SidebarThumbnail from "./SidebarThumbnail.svelte";
    import SidebarTitle from "./SidebarTitle.svelte";

    let { replie, podcastsActifs, radiosActives, onnav: nav }: {
        replie: boolean;
        podcastsActifs: boolean;
        radiosActives: boolean;
        onnav: (path: string) => void;
    } = $props();

    const pathname = $derived(page.url.pathname);

    const podcastsNouveaux = $derived($podcastStore.podcasts.reduce((n, p) => n + p.new_count, 0));
    const podcastsCouvertures = $derived($podcastStore.podcasts.map((p) => p.cover_path).filter((c): c is string => !!c));
    // Podcasts favoris : chacun sa ligne sous « Podcasts ».
    const podcastsFavoris = $derived($podcastStore.podcasts.filter((p) => p.pinned).sort((a, b) => a.title.localeCompare(b.title)));
    const newCountLabel = (n: number) => `${n.toLocaleString($lang)} ${$t(n === 1 ? "podcasts.new_one" : "podcasts.new_n")}`;
</script>

{#if !replie}
    <SidebarTitle titre={$t("podcasts.kicker")} aide={$t("podcasts.title")} onclick={() => nav(podcastsActifs ? "/podcasts" : "/radios")} />
{/if}
{#if podcastsActifs}
<SidebarRow
    titre={$t("podcasts.title")}
    sousTitre={podcastsNouveaux > 0
        ? newCountLabel(podcastsNouveaux)
        : $podcastStore.podcasts.length === 0
          ? $t("sidebar.podcasts_none")
          : `${$podcastStore.podcasts.length.toLocaleString($lang)} ${$t($podcastStore.podcasts.length === 1 ? "podcasts.count_one" : "podcasts.count_n")}`}
    {replie}
    actif={pathname.startsWith("/podcasts") && !podcastsFavoris.some((p) => pathname === `/podcasts/${p.id}`)}
    onclick={() => nav("/podcasts")}
>
    {#snippet vignette()}
        <SidebarThumbnail couvertures={podcastsCouvertures} couleur="#8b5cf6" icone="material-symbols:podcasts-rounded" />
    {/snippet}
</SidebarRow>
{#each podcastsFavoris as p (p.id)}
    <SidebarRow
        titre={p.title}
        sousTitre={p.new_count > 0 ? newCountLabel(p.new_count) : (p.author ?? $t("podcasts.kicker_podcast"))}
        {replie}
        actif={pathname === `/podcasts/${p.id}`}
        onclick={() => nav(`/podcasts/${p.id}`)}
    >
        {#snippet vignette()}
            <SidebarThumbnail couvertures={p.cover_path ? [p.cover_path] : []} couleur="#8b5cf6" icone="material-symbols:podcasts-rounded" />
        {/snippet}
    </SidebarRow>
{/each}
{/if}
{#if radiosActives}
<SidebarRow
    titre={$t("radios.title")}
    sousTitre={$radioStore.radios.length === 0
        ? $t("sidebar.radios_none")
        : `${$radioStore.radios.length.toLocaleString($lang)} ${$t($radioStore.radios.length === 1 ? "radios.favorites_one" : "radios.favorites_n")}`}
    {replie}
    actif={pathname.startsWith("/radios")}
    onclick={() => nav("/radios")}
>
    {#snippet vignette()}
        <!-- Le logo de la dernière radio écoutée ; à défaut, le poste. -->
        {#if $radioStore.recent[0]}
            <RadioLogo path={$radioStore.recent[0].logo_path} favicon={$radioStore.recent[0].favicon_url} icone={18} class="w-full h-full rounded-[inherit]" />
        {:else}
            <SidebarThumbnail couvertures={[]} couleur="#f43f5e" icone="material-symbols:radio-rounded" />
        {/if}
    {/snippet}
</SidebarRow>
{/if}
