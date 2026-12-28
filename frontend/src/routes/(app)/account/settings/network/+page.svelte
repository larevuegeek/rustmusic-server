<script lang="ts">
  // Réseau & DLNA (0.4) : lecteurs réseau (UPnP, AirPlay), serveur DLNA, services en ligne.
  // Les appareils et le partage DLNA sont ceux de la maison : un administrateur les règle
  // pour tout le serveur. Chaque profil choisit s'il cherche les portraits d'artistes.
  import Icon from "@iconify/svelte";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { t } from "#lib/i18n/i18n.ts";
  import { sendJson } from "#lib/api/json.ts";
  import { failureOf } from "#lib/api/notify.ts";
  import { outputStore, rendererKind, type NetworkRenderer } from "#lib/stores/audio/output.store.ts";
  import { settingsStore } from "#lib/stores/settings/settings.store.ts";
  import OptionGroup from "#lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "#lib/components/ui/input/OptionItem.svelte";
  import OptionBlock from "#lib/components/ui/input/OptionBlock.svelte";
  import TextField from "#lib/components/ui/input/TextField.svelte";
  import ToggleSwitch from "#lib/components/ui/input/ToggleSwitch.svelte";
  import GhostButton from "#lib/components/ui/button/GhostButton.svelte";
  import Badge from "#lib/components/ui/text/Badge.svelte";
  import { copyText } from "#lib/utils/clipboard.ts";
  import { formatNumber } from "#lib/utils/format.ts";
  import { inTurn } from "#lib/utils/inTurn.ts";

  const admin = $derived(page.data.me?.user.role === "admin");

  // ─── Lecteurs réseau ───
  const familles = $derived($outputStore.families);
  const choisi = $derived($outputStore.selected);
  let erreurAppareil = $state<string | null>(null);

  async function choisir(renderer: NetworkRenderer | null) {
    erreurAppareil = null;
    erreurAppareil = await outputStore.choose(renderer, $t("msg.appareil_injoignable"));
  }

  const airplay2 = $derived(!!familles?.airplay && familles.airplay2);
  let oubli = $state(false);
  async function oublierAssocies() {
    oubli = true;
    await outputStore.forgetPaired();
    oubli = false;
  }

  // ─── Serveur DLNA (GET/PUT /api/admin/dlna, start, stop) ───
  type Dlna = {
    status: { running: boolean; friendly_name: string; port: number; url: string | null };
    shared: number[];
    libraries: { id: number; name: string; tracks: number }[];
  };
  let dlna = $state<Dlna | null>(null);
  let dlnaBusy = $state(false);
  let dlnaErreurs = $state<Record<string, string>>({});
  let dlnaNotice = $state<string | null>(null);
  let copie = $state(false);
  const enLigne = $derived(dlna?.status.running ?? false);

  const tour = inTurn();
  async function dlnaCall(url: string, method: "GET" | "PUT" | "POST", body?: unknown) {
    dlnaBusy = true;
    dlnaErreurs = {};
    const { result, error } = await sendJson<Dlna>(url, method, body);
    dlnaBusy = false;
    // Un refus qui ne vise pas un champ affiché s'écrit sous le groupe, comme une panne.
    dlnaNotice = error ?? (result && !result.valid && !result.errors.friendly_name && !result.errors.port ? failureOf({ result, error }) : null);
    if (result && !result.valid) dlnaErreurs = result.errors;
    if (result?.data) dlna = result.data;
    // Le menu des sorties du lecteur montre aussi l'état du partage
    if (method !== "GET") void outputStore.init(true);
  }

  onMount(() => {
    if (admin) void dlnaCall("/api/admin/dlna", "GET");
  });

  // Ils partent en bloc : l'un après l'autre, chacun avec ce que le précédent a enregistré.
  const saveDlna = (changes: (d: Dlna) => Partial<{ friendly_name: string; port: number; library_ids: number[] }>) =>
    tour(async () => {
      if (!dlna) return;
      await dlnaCall("/api/admin/dlna", "PUT", {
        friendly_name: dlna.status.friendly_name,
        port: dlna.status.port,
        library_ids: dlna.shared,
        ...changes(dlna),
      });
    });

  function toggleDlna() {
    if (!dlna || dlnaBusy) return;
    void dlnaCall(enLigne ? "/api/admin/dlna/stop" : "/api/admin/dlna/start", "POST");
  }

  function toggleShared(id: number) {
    void saveDlna((d) => ({ library_ids: d.shared.includes(id) ? d.shared.filter((x) => x !== id) : [...d.shared, id] }));
  }

  async function copier() {
    if (!dlna?.status.url || !(await copyText(dlna.status.url))) return;
    copie = true;
    setTimeout(() => (copie = false), 1500);
  }

  // Absent des réglages d'une installation antérieure : « actif » par défaut.
  const autoArtistImages = $derived($settingsStore.auto_download_artist_images !== "false");
</script>

{#if admin}
  <!-- ─── Lecteurs réseau : désactivés par défaut, rien ne part sur le réseau sans eux ─── -->
  <OptionGroup foldKey="network_player.group" title={$t("network_player.group")} hint={$t("network_player.group_hint")}>
    {#snippet action()}<Badge tone="amber">{$t("settings.beta_badge")}</Badge>{/snippet}
    {#if familles}
      <OptionItem
        title={$t("network_player.toggle")}
        desc={$t("network_player.toggle_desc")}
        keywords="wiim upnp dlna ampli renderer cast"
        onclick={() => outputStore.setFamily("upnp", !familles.upnp)}
      >
        <ToggleSwitch checked={familles.upnp} label={$t("network_player.toggle")} onclick={() => outputStore.setFamily("upnp", !familles.upnp)} />
      </OptionItem>
      <OptionItem
        title={$t("network_player.airplay_toggle")}
        desc={$t("network_player.airplay_toggle_desc")}
        keywords="airplay apple raop onkyo denon"
        onclick={() => outputStore.setFamily("airplay", !familles.airplay)}
      >
        <ToggleSwitch checked={familles.airplay} label={$t("network_player.airplay_toggle")} onclick={() => outputStore.setFamily("airplay", !familles.airplay)} />
      </OptionItem>
      <!-- À l'essai ; sans effet tant qu'AirPlay est éteint. -->
      <OptionItem
        title={$t("server.airplay2_toggle")}
        desc={familles.airplay ? $t("server.airplay2_toggle_desc") : $t("server.airplay2_needs_airplay")}
        keywords="airplay apple tv homepod"
        disabled={!familles.airplay}
        onclick={() => outputStore.setFamily("airplay2", !airplay2)}
      >
        <!-- Téléphone : pastille au-dessus, pour laisser la largeur au texte. -->
        <div class="flex flex-col sm:flex-row items-center gap-2">
          <Badge tone="amber">{$t("server.airplay2_trial")}</Badge>
          <ToggleSwitch checked={airplay2} disabled={!familles.airplay} label={$t("server.airplay2_toggle")} onclick={() => outputStore.setFamily("airplay2", !airplay2)} />
        </div>
      </OptionItem>
      {#if $outputStore.paired > 0}
        <OptionItem title={$t("server.airplay2_paired")} desc={$t("server.airplay2_paired_desc")} keywords="airplay code">
          <GhostButton icon="material-symbols:link-off-rounded" label={$t("server.airplay2_forget")} busy={oubli} onclick={oublierAssocies} />
        </OptionItem>
      {/if}
    {/if}
  </OptionGroup>

  {#if familles && (familles.upnp || familles.airplay)}
    <!-- Le lecteur choisi : la lecture s'y lance depuis le menu des sorties du lecteur. -->
    <OptionGroup foldKey="network_player.devices" title={$t("server.settings_network_player")} hint={$t("ui.la_lecture_se_lance_depuis_le_menu_d_un")}>
      {#snippet action()}
        <GhostButton
          icon="material-symbols:refresh-rounded"
          label={$outputStore.searching ? $t("network_player.searching") : $t("network_player.search")}
          busy={$outputStore.searching}
          onclick={() => outputStore.discover()}
        />
      {/snippet}
      {#if choisi}
        <OptionBlock keywords={choisi.name} class="flex items-center gap-4 px-5 py-4 leading-[1.2]">
          <span class="relative shrink-0 flex w-2.5 h-2.5">
            <span class="relative w-2.5 h-2.5 rounded-full bg-(--rg-g)"></span>
          </span>
          <div class="flex-1 min-w-0">
            <p class="text-[15px] font-semibold text-(--rg-gtx) truncate">{choisi.name}</p>
            <p class="mt-0.75 text-[13px] text-(--rg-mu) truncate">{rendererKind(choisi)} · {choisi.manufacturer} {choisi.model} · {choisi.ip}</p>
          </div>
          <GhostButton icon="material-symbols:link-off-rounded" label={$t("ui.ne_plus_utiliser")} onclick={() => choisir(null)} />
        </OptionBlock>
      {/if}
      {#each $outputStore.renderers.filter((r) => r.id !== choisi?.id) as appareil (appareil.id)}
        <OptionItem title={appareil.name} desc="{rendererKind(appareil)} · {appareil.manufacturer} {appareil.model} · {appareil.ip}" keywords="lecteur réseau">
          {#snippet lead()}
            <span class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)">
              <Icon icon={appareil.kind === "airplay" ? "material-symbols:airplay-rounded" : "material-symbols:speaker-outline-rounded"} width="18" />
            </span>
          {/snippet}
          <GhostButton icon="material-symbols:check-rounded" label={$t("settings.audio_devices_select_short")} onclick={() => choisir(appareil)} />
        </OptionItem>
      {:else}
        {#if !choisi}
          <OptionBlock keywords={$t("msg.aucun_lecteur_choisi")} class="px-5 py-4 text-[13px] text-(--rg-mu)">
            {$outputStore.searched && !$outputStore.searching ? $t("network_player.none") : $t("msg.aucun_lecteur_choisi")}
          </OptionBlock>
        {/if}
      {/each}
      {#if erreurAppareil}
        <OptionBlock keywords="" class="px-5 py-3 text-[13px] text-red-600 dark:text-red-400">{erreurAppareil}</OptionBlock>
      {/if}
    </OptionGroup>
  {/if}

  <!-- ─── Serveur DLNA ─── -->
  <OptionGroup foldKey="settings.dlna_group" title={$t("settings.dlna_group")} hint={$t("settings.dlna_group_hint")}>
    {#if dlna}
      <OptionItem
        title={$t("settings.dlna_share")}
        desc={dlna.shared.length ? $t("settings.dlna_enabled_desc") : $t("server.settings_dlna_need_library")}
        keywords="dlna upnp sonos"
        disabled={!enLigne && !dlna.shared.length}
        onclick={dlnaBusy ? undefined : toggleDlna}
      >
        <ToggleSwitch checked={enLigne} disabled={dlnaBusy || (!enLigne && !dlna.shared.length)} label={$t("settings.dlna_share")} onclick={toggleDlna} />
      </OptionItem>

      {#if enLigne && dlna.status.url}
        <OptionBlock keywords="{$t('settings.dlna_active')} url adresse" class="flex items-center gap-4 px-5 py-4 leading-[1.2]">
          <span class="relative shrink-0 flex w-2.5 h-2.5">
            <span class="absolute inset-0 rounded-full bg-(--rg-g) opacity-50 animate-ping"></span>
            <span class="relative w-2.5 h-2.5 rounded-full bg-(--rg-g)"></span>
          </span>
          <div class="flex-1 min-w-0">
            <p class="text-[15px] font-semibold text-(--rg-gtx)">{$t("settings.dlna_active")}</p>
            <p class="mt-0.75 font-mono text-[13px] text-(--rg-mu) truncate" title={dlna.status.url}>{dlna.status.url}</p>
          </div>
          <GhostButton
            icon={copie ? "material-symbols:check-rounded" : "material-symbols:content-copy-outline-rounded"}
            label={copie ? $t("settings.dlna_copied") : $t("settings.dlna_copy_url")}
            onclick={copier}
          />
        </OptionBlock>
      {/if}

      <OptionItem title={$t("settings.dlna_friendly_name")} desc={dlnaErreurs.friendly_name ?? $t("settings.dlna_friendly_name_desc")}>
        <TextField
          value={dlna.status.friendly_name}
          label={$t("settings.dlna_friendly_name")}
          maxlength={64}
          class="w-56 max-sm:w-40"
          onchange={(v) => v.trim() && v.trim() !== dlna?.status.friendly_name && saveDlna(() => ({ friendly_name: v.trim() }))}
        />
      </OptionItem>
      <OptionItem title={$t("settings.dlna_port")} desc={dlnaErreurs.port ?? $t("settings.dlna_port_desc")} keywords="http">
        <TextField
          type="number"
          value={dlna.status.port}
          label={$t("settings.dlna_port")}
          min={1}
          max={65535}
          mono
          class="w-24"
          onchange={(v) => {
            const port = parseInt(v, 10);
            if (Number.isFinite(port) && port >= 1 && port <= 65535 && port !== dlna?.status.port) saveDlna(() => ({ port }));
          }}
        />
      </OptionItem>
      <!-- Ce que voient les téléviseurs et les amplis : les bibliothèques cochées. -->
      {#each dlna.libraries as library (library.id)}
        <OptionItem
          title={library.name}
          desc={$t("server.settings_dlna_library", { n: formatNumber(library.tracks) })}
          keywords="dlna bibliothèque partagée"
          onclick={() => toggleShared(library.id)}
        >
          {#snippet lead()}
            <Icon icon="material-symbols:library-music-outline-rounded" width="20" class="shrink-0 text-(--rg-mu)" />
          {/snippet}
          <ToggleSwitch checked={dlna.shared.includes(library.id)} label={library.name} onclick={() => toggleShared(library.id)} />
        </OptionItem>
      {/each}
    {/if}
    {#if dlnaNotice}
      <OptionBlock keywords="" class="px-5 py-3 text-[13px] text-red-600 dark:text-red-400">{dlnaNotice}</OptionBlock>
    {/if}
  </OptionGroup>
{/if}

<!-- ─── Services en ligne : seul Deezer est interrogé sans demande explicite ─── -->
<OptionGroup foldKey="settings.online_group" title={$t("settings.online_group")} hint={$t("settings.online_group_hint")}>
  <OptionItem
    title={$t("settings.auto_download_artist_images")}
    desc={$t("settings.auto_download_artist_images_desc")}
    keywords="deezer portrait"
    onclick={() => settingsStore.toggle("auto_download_artist_images")}
  >
    <ToggleSwitch
      checked={autoArtistImages}
      label={$t("settings.auto_download_artist_images")}
      onclick={() => settingsStore.toggle("auto_download_artist_images")}
    />
  </OptionItem>
</OptionGroup>
