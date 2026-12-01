<script lang="ts">
  // Écoute en ligne (0.4) : podcasts et radios, chacun activable pour le profil, puis le
  // suivi d'écoute (ListenBrainz, Last.fm). Au-dessus, pour un administrateur, ce que le
  // serveur ouvre à tous (les annuaires ne sont contactés qu'une fois activés) et les réglages
  // des épisodes, communs à tout le serveur (lecture, vitesse, vérification, ménage).
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { t, lang } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { sendOrToast } from "$lib/api/notify";
  import { apiFetch } from "$lib/api/http";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { onlineFeatures } from "$lib/stores/online/online.store";
  import { podcastStore } from "$lib/stores/podcast/podcast.store";
  import { radioStore } from "$lib/stores/radio/radio.store";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import { countryOptions } from "$lib/utils/podcastCountry";
  import { formatSize } from "$lib/utils/format";
  import type { DownloadView } from "$lib/types/response/online";
  import Dialog from "$lib/components/ui/dialog/Dialog.svelte";
  import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
  import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
  import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
  import Badge from "$lib/components/ui/text/Badge.svelte";
  import ListenBrainzSettings from "$lib/components/settings/ListenBrainzSettings.svelte";
  import LastfmSettings from "$lib/components/settings/LastfmSettings.svelte";

  const admin = $derived(page.data.me?.user.role === "admin");

  // ─── Réglages du serveur (administrateur) ───
  // GET/PUT /api/admin/settings/online : `podcasts`, `radios` et les réglages des épisodes.
  type ServerOnline = {
    podcasts: boolean;
    radios: boolean;
    podcast_play_mode: string;
    podcast_speed: string;
    podcast_refresh: string;
    podcast_cleanup: string;
  };
  const SERVEUR_DEFAUT: ServerOnline = {
    podcasts: false, radios: false, podcast_play_mode: "stream", podcast_speed: "1", podcast_refresh: "6h", podcast_cleanup: "24h",
  };
  let serveur = $state<ServerOnline | null>(null);

  onMount(async () => {
    if (!admin) return;
    const { result } = await sendJson<Partial<ServerOnline>>("/api/admin/settings/online");
    serveur = { ...SERVEUR_DEFAUT, ...(result?.data ?? {}) };
  });

  async function saveServeur(changes: Partial<ServerOnline>) {
    if (!serveur) return;
    const avant = serveur;
    serveur = { ...serveur, ...changes };
    const { result, error } = await sendJson("/api/admin/settings/online", "PUT", serveur);
    if (error || !result?.valid) {
      serveur = avant;
      toasts.push({ type: "error", title: error ?? $t("msg.enregistrement_impossible") });
      return;
    }
    // Les pages Podcasts et Radios relisent ce que le serveur ouvre
    void onlineFeatures.load(true);
  }

  // ─── Profil ───
  const podcasts = $derived($settingsStore.podcasts === "true");
  const radios = $derived($settingsStore.radios === "true");
  const paysOptions = $derived(countryOptions($lang, $t("podcasts.country_auto")));
  const SPEEDS = [0.75, 1, 1.25, 1.5, 1.75, 2];

  // Historique d'écoute (podcasts : écouté et reprise ; radios : dernières écoutées et titres passés), après confirmation.
  function clearHistory(kind: "podcasts" | "radios") {
    popinStore.open($t(`${kind}.clear_history`), Dialog, {
      message: $t(`${kind}.clear_history_confirm`),
      confirmText: $t("common.delete"),
      cancelText: $t("common.cancel"),
      variant: "danger",
      onConfirm: async () => {
        await sendOrToast(`/api/${kind}/history`, "DELETE");
        await (kind === "podcasts" ? podcastStore.refresh() : radioStore.refresh());
        toasts.push({ type: "success", title: $t(`${kind}.history_cleared`) });
      },
    });
  }

  // ─── OPML : les abonnements, échangés avec les autres applis de podcasts ───
  let opml = $state<"import" | "export" | null>(null);
  let fichierOpml: HTMLInputElement | undefined = $state();

  async function importOpml(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    opml = "import";
    const body = new FormData();
    body.append("file", file);
    const { result, error } = await sendJson<{ added: number; existing: number; failed: number }>("/api/podcasts/opml", "POST", body);
    opml = null;
    const r = result?.valid ? result.data : null;
    if (!r) {
      toasts.push({ type: "error", title: $t("podcasts.opml_import"), message: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
      return;
    }
    await podcastStore.refresh();
    const message = $t("podcasts.opml_imported").replace("{added}", String(r.added)).replace("{existing}", String(r.existing))
      + (r.failed ? " · " + $t("podcasts.opml_failed").replace("{n}", String(r.failed)) : "");
    toasts.push({ type: r.added || r.existing ? "success" : "error", title: $t("podcasts.opml_import"), message });
  }

  // Le fichier est servi par le serveur : un lien de téléchargement suffit.
  async function exportOpml() {
    opml = "export";
    try {
      const res = await apiFetch("/api/podcasts/opml");
      if (!res.ok) throw new Error();
      const url = URL.createObjectURL(await res.blob());
      const a = Object.assign(document.createElement("a"), { href: url, download: "rustmusic-podcasts.opml" });
      a.click();
      URL.revokeObjectURL(url);
      toasts.push({ type: "success", title: $t("podcasts.opml_export"), message: $t("podcasts.opml_exported").replace("{n}", String($podcastStore.podcasts.length)) });
    } catch {
      toasts.push({ type: "error", title: $t("podcasts.opml_export"), message: $t("msg.impossible_de_contacter_le_serveur") });
    } finally {
      opml = null;
    }
  }

  // Place prise par les épisodes téléchargés du profil.
  let occupe = $state<number | null>(null);
  $effect(() => {
    if (!podcasts) return;
    if (!$podcastStore.loaded) void podcastStore.refresh();
    sendJson<DownloadView[]>("/api/podcasts/downloads").then(({ result }) => (occupe = (result?.data ?? []).reduce((s, d) => s + d.size, 0)));
  });
</script>

{#if admin && serveur}
  <!-- ─── Ce que le serveur ouvre à tous les profils ─── -->
  <OptionGroup foldKey="online-server" title={$t("server.online_features")} hint={$t("server.settings_online_server_hint")}>
    <OptionItem
      title={$t("msg.podcasts")}
      desc={$t("msg.annuaire_apple_podcasts_abonnements_veri")}
      keywords="podcast serveur administrateur apple"
      onclick={() => saveServeur({ podcasts: !serveur?.podcasts })}
    >
      <ToggleSwitch checked={serveur.podcasts} label={$t("msg.podcasts")} onclick={() => saveServeur({ podcasts: !serveur?.podcasts })} />
    </OptionItem>
    <OptionItem
      title={$t("msg.radios")}
      desc={$t("msg.annuaire_radio_browser_info_et_relais_de")}
      keywords="radio serveur administrateur radio-browser"
      onclick={() => saveServeur({ radios: !serveur?.radios })}
    >
      <ToggleSwitch checked={serveur.radios} label={$t("msg.radios")} onclick={() => saveServeur({ radios: !serveur?.radios })} />
    </OptionItem>
  </OptionGroup>
{/if}

<OptionGroup foldKey="online-podcasts" title={$t("podcasts.settings_group")} hint={$t("podcasts.settings_group_hint")}>
  {#snippet action()}<Badge tone="amber">{$t("settings.beta_badge")}</Badge>{/snippet}
  <OptionItem
    title={$t("podcasts.toggle")}
    desc={$t("podcasts.toggle_desc")}
    keywords="podcast podcasts rss flux épisodes abonnements apple"
    onclick={() => settingsStore.toggle("podcasts")}
  >
    <ToggleSwitch checked={podcasts} label={$t("podcasts.toggle")} onclick={() => settingsStore.toggle("podcasts")} />
  </OptionItem>

  {#if podcasts}
    {#if admin && serveur}
      <OptionItem title={$t("podcasts.play_mode")} desc="{$t('podcasts.play_mode_desc')} {$t('server.settings_server_wide')}" keywords="podcast lecture téléchargement streaming">
        <SegmentedControl variant="discret" label={$t("podcasts.play_mode")} value={serveur.podcast_play_mode}
                          onchange={(v) => saveServeur({ podcast_play_mode: v })}
                          options={[
                            { value: "stream", label: $t("podcasts.play_mode_stream") },
                            { value: "download", label: $t("podcasts.play_mode_download") },
                          ]} />
      </OptionItem>
    {/if}
    <OptionItem title={$t("podcasts.country")} desc={$t("podcasts.country_desc")} keywords="podcast pays country classement annuaire langue">
      <MenuSelect value={$settingsStore.podcast_country} onchange={(v) => settingsStore.set("podcast_country", v)}
                  options={paysOptions} menuClass="w-64 max-h-80 overflow-y-auto" />
    </OptionItem>
    {#if admin && serveur}
      <OptionItem title={$t("podcasts.speed_default")} desc="{$t('podcasts.speed_default_desc')} {$t('server.settings_server_wide')}" keywords="podcast vitesse lecture rapide accélérer">
        <MenuSelect value={serveur.podcast_speed} onchange={(v) => saveServeur({ podcast_speed: v })}
                    options={SPEEDS.map((v) => ({ value: String(v), label: `${v.toLocaleString($lang)}×` }))} menuClass="w-40" />
      </OptionItem>
      <OptionItem title={$t("podcasts.refresh")} desc="{$t('podcasts.refresh_desc')} {$t('server.settings_server_wide')}" keywords="podcast vérifier nouveaux épisodes actualiser automatique">
        <MenuSelect value={serveur.podcast_refresh} onchange={(v) => saveServeur({ podcast_refresh: v })}
                    options={["never", "1h", "6h", "24h"].map((v) => ({ value: v, label: $t(`podcasts.refresh_${v}`) }))} menuClass="w-56" />
      </OptionItem>
      <OptionItem title={$t("podcasts.cleanup")} desc="{$t('podcasts.cleanup_desc')} {$t('server.settings_server_wide')}" keywords="podcast ménage effacer écoutés téléchargements espace">
        <MenuSelect value={serveur.podcast_cleanup} onchange={(v) => saveServeur({ podcast_cleanup: v })}
                    options={["never", "now", "24h", "7d", "30d"].map((v) => ({ value: v, label: $t(`podcasts.cleanup_${v}`) }))} menuClass="w-56" />
      </OptionItem>
    {/if}
    <OptionItem title={$t("podcasts.opml")} desc={$t("podcasts.opml_desc")} keywords="podcast opml import export abonnements sauvegarde">
      <div class="flex flex-wrap gap-2">
        <input bind:this={fichierOpml} type="file" accept=".opml,.xml,text/xml,application/xml" class="hidden" onchange={importOpml} />
        <GhostButton icon="material-symbols:upload-file-outline-rounded" label={$t("podcasts.opml_import_short")} busy={opml === "import"} disabled={opml !== null} onclick={() => fichierOpml?.click()} />
        <GhostButton icon="material-symbols:download-rounded" label={$t("podcasts.opml_export_short")} busy={opml === "export"} disabled={opml !== null} onclick={exportOpml} />
      </div>
    </OptionItem>
    <OptionItem title={$t("podcasts.clear_history")} desc={$t("podcasts.clear_history_desc")} keywords="podcast historique écoute effacer reprise écoutés">
      <GhostButton icon="material-symbols:history-off-rounded" label={$t("podcasts.clear_history_short")} danger onclick={() => clearHistory("podcasts")} />
    </OptionItem>
    <OptionItem title={$t("podcasts.downloads")}
                desc={$t("podcasts.space_used").replace("{size}", formatSize(occupe ?? 0) || "0")}
                keywords="podcast téléchargements cache espace disque vider supprimer">
      <GhostButton icon="material-symbols:download-for-offline-outline-rounded" label={$t("podcasts.manage_downloads")} onclick={() => goto("/podcasts/downloads")} />
    </OptionItem>
    <OptionBlock keywords={$t("podcasts.network_title")} class="flex gap-3.5 px-5 py-4 leading-[1.25]">
      <Icon icon="material-symbols:public" width="20" class="shrink-0 mt-px text-(--rg-mu)" />
      <div class="min-w-0">
        <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("podcasts.network_title")}</p>
        <p class="mt-0.75 text-[13px] text-(--rg-mu) text-pretty">{$t("podcasts.network_desc")}</p>
      </div>
    </OptionBlock>
  {/if}
</OptionGroup>

<OptionGroup foldKey="online-radios" title={$t("radios.settings_group")} hint={$t("radios.settings_group_hint")}>
  {#snippet action()}<Badge tone="amber">{$t("settings.beta_badge")}</Badge>{/snippet}
  <OptionItem
    title={$t("radios.toggle")}
    desc={$t("radios.toggle_desc")}
    keywords="radio radios webradio direct flux stream"
    onclick={() => settingsStore.toggle("radios")}
  >
    <ToggleSwitch checked={radios} label={$t("radios.toggle")} onclick={() => settingsStore.toggle("radios")} />
  </OptionItem>

  {#if radios}
    <!-- Pays du classement de la page Radios (0.4 : le menu de cette page, retenu dans le profil) ; les deux suivent la même clé. -->
    <OptionItem title={$t("server.settings_radio_country")} desc={$t("server.settings_radio_country_desc")} keywords="radio pays country classement annuaire populaires">
      <MenuSelect value={$settingsStore.radio_country} onchange={(v) => settingsStore.set("radio_country", v)}
                  options={paysOptions} menuClass="w-64 max-h-80 overflow-y-auto" />
    </OptionItem>
    <OptionItem title={$t("radios.clear_history")} desc={$t("radios.clear_history_desc")} keywords="radio historique dernières écoutées titres effacer">
      <GhostButton icon="material-symbols:history-off-rounded" label={$t("radios.clear_history_short")} danger onclick={() => clearHistory("radios")} />
    </OptionItem>
    <OptionBlock keywords={$t("radios.network_title")} class="flex gap-3.5 px-5 py-4 leading-[1.25]">
      <Icon icon="material-symbols:public" width="20" class="shrink-0 mt-px text-(--rg-mu)" />
      <div class="min-w-0">
        <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("radios.network_title")}</p>
        <p class="mt-0.75 text-[13px] text-(--rg-mu) text-pretty">{$t("radios.network_desc")}</p>
      </div>
    </OptionBlock>
  {/if}
</OptionGroup>

<!-- ─── Suivi d'écoute, par profil ─── -->
<div id="scrobble" class="contents">
  <ListenBrainzSettings />
  <LastfmSettings />
</div>
