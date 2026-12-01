<script lang="ts">
  // Stockage & données (0.4) : entretien des bibliothèques, artistes multiples, export automatique
  // des playlists, sauvegarde (export / import) et données du serveur. Ce qui touche toute la
  // machine (portraits, cache d'images, artistes, dossier d'export, sauvegarde, remise à zéro)
  // est réservé à un administrateur ; un profil entretient ses propres bibliothèques.
  import Icon from "@iconify/svelte";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { invalidateAll } from "$app/navigation";
  import { t, lang } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { sendOrToast } from "$lib/api/notify";
  import { apiFetch } from "$lib/api/http";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import { libraryStore } from "$lib/stores/library/library.store";
  import { artistCheck, openArtistReport } from "$lib/stores/library/artistCheck.store";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { formatSize } from "$lib/utils/format";
  import type { Library } from "$lib/types/response/library";
  import type { Playlist } from "$lib/types/response/playlist";
  import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
  import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
  import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import TextField from "$lib/components/ui/input/TextField.svelte";
  import FormInput from "$lib/components/ui/input/FormInput.svelte";
  import ImportPreviewPopin, { type ImportReport } from "$lib/components/settings/ImportPreviewPopin.svelte";

  const admin = $derived(page.data.me?.user.role === "admin");
  const libraries = $derived((page.data.libraries ?? []) as Library[]);
  const playlists = $derived((page.data.playlists ?? []) as Playlist[]);

  /** « 3 playlists » : clé `_one` ou `_n` selon le nombre. */
  const nb = (n: number, cle: string) => $t(n === 1 ? `${cle}_one` : `${cle}_n`).replace("{n}", n.toLocaleString($lang));
  const premiereErreur = (r: { errors?: Record<string, string> } | null | undefined, e: string | null) => e ?? Object.values(r?.errors ?? {})[0] ?? $t("msg.operation_impossible");

  // ─── Bibliothèques ───
  let rescanning = $state(false);
  let fetchingImages = $state(false);
  let fetchingCovers = $state(false);
  let cleaningImages = $state(false);
  let repairingLinks = $state(false);

  // Un scan à la fois sur le serveur : les bibliothèques passent l'une après l'autre.
  async function handleRescan() {
    rescanning = true;
    for (const lib of libraries) {
      const { result, error } = await sendJson<boolean>(`/api/libraries/${lib.id}/scan`, "POST");
      if (error || !result?.valid) {
        toasts.push({ type: "error", title: $t("settings.rescan_library"), message: premiereErreur(result, error) });
        break;
      }
      // Suivi de près ; on attend la fin de celui-ci avant le suivant
      libraryStore.refresh();
      await new Promise<void>((resolve) => {
        const stop = libraryStore.subscribe((s) => {
          if (!s.isImporting) queueMicrotask(() => { stop(); resolve(); });
        });
      });
    }
    rescanning = false;
  }

  // En tâche de fond côté serveur : la barre d'état suit la progression.
  async function lancer(url: string, titre: string, etat: (v: boolean) => void) {
    etat(true);
    const { result, error } = await sendJson(url, "POST");
    etat(false);
    if (error || !result?.valid) toasts.push({ type: "error", title: titre, message: premiereErreur(result, error) });
    else {
      toasts.push({ type: "success", title: titre, message: $t("server.settings_task_started") });
      libraryStore.poke();
    }
  }

  const handleFetchArtistImages = () => lancer("/api/covers/artists/fetch-all", $t("settings.storage_artist_images"), (v) => (fetchingImages = v));

  async function handleFetchAlbumCovers() {
    fetchingCovers = true;
    for (const lib of libraries) await sendJson(`/api/covers/libraries/${lib.id}/fetch-all`, "POST");
    fetchingCovers = false;
    libraryStore.poke();
    toasts.push({ type: "success", title: $t("settings.album_covers"), message: $t("server.settings_task_started") });
  }

  async function handleCleanImages() {
    cleaningImages = true;
    const { result, error } = await sendJson<{ removed?: number; freed?: number } | number>("/api/covers/clean", "POST");
    cleaningImages = false;
    if (error || !result?.valid) toasts.push({ type: "error", title: $t("settings.clean_images"), message: premiereErreur(result, error) });
    else toasts.push({ type: "success", title: $t("settings.clean_images"), message: $t("server.settings_clean_done") });
  }

  /** Aucun fichier relu : le tag est déjà en base. */
  async function handleRepairArtistLinks() {
    repairingLinks = true;
    const total = { tracks_multi: 0, links_created: 0, artists_created: 0, main_artist_fixed: 0 };
    let erreur: string | null = null;
    for (const lib of libraries) {
      const { result, error } = await sendJson<typeof total>(`/api/libraries/${lib.id}/repair-artists`, "POST");
      if (error || !result?.valid || !result.data) {
        erreur = premiereErreur(result, error);
        break;
      }
      for (const k of Object.keys(total) as (keyof typeof total)[]) total[k] += result.data[k] ?? 0;
    }
    repairingLinks = false;
    if (erreur) {
      toasts.push({ type: "error", title: $t("settings.repair_links"), message: erreur });
      return;
    }
    await invalidateAll();
    toasts.push({
      type: "success",
      title: $t("settings.repair_links"),
      message: total.links_created === 0 && total.main_artist_fixed === 0
        ? $t("settings.repair_links_none")
        : $t("settings.repair_links_done")
            .replace("{links}", String(total.links_created))
            .replace("{multi}", String(total.tracks_multi))
            .replace("{artists}", String(total.artists_created))
            .replace("{fixed}", String(total.main_artist_fixed)),
    });
  }

  // ─── Artistes multiples : vérification automatique après chaque scan (réglage du serveur) ───
  // GET/PUT /api/libraries/artists/auto { auto } : réglage du serveur (administrateurs).
  let artistAuto = $state<boolean | null>(null);
  async function toggleArtistAuto() {
    const next = !artistAuto;
    artistAuto = next;
    const { result } = await sendJson("/api/libraries/artists/auto", "PUT", { auto: next });
    if (!result?.valid) {
      artistAuto = !next;
      toasts.push({ type: "error", title: $t("artist_split.auto"), message: $t("msg.enregistrement_impossible") });
    }
  }

  // ─── Export automatique des playlists ───
  type ExportSettings = { dir: string; format: "m3u8" | "m3u"; relative: boolean };
  type ExportReport = { no_dir: boolean; playlists: number; written: number; tracks: number; errors: string[] };
  let exportSettings = $state<ExportSettings | null>(null);
  let exportErreur = $state<string | null>(null);
  let exportingPlaylists = $state(false);
  let lastExport = $state<ExportReport | null>(null);
  const exported = $derived(playlists.filter((p) => p.auto_export));
  // Celles qui peuvent l'être : hors mix du jour.
  const exportable = $derived(playlists.filter((p) => !p.is_mix));

  async function saveExport(changes: Partial<ExportSettings>) {
    if (!exportSettings) return;
    const next = { ...exportSettings, ...changes };
    const { result } = await sendJson<ExportSettings>("/api/admin/settings/playlist-export", "PUT", next);
    exportErreur = result && !result.valid ? (Object.values(result.errors)[0] ?? null) : null;
    if (result?.valid) {
      exportSettings = result.data ?? next;
      // Format ou dossier changés : les fichiers suivent aussitôt.
      if (exported.length && exportSettings.dir) void exportNow();
    }
  }

  async function exportNow() {
    exportingPlaylists = true;
    const { result } = await sendJson<ExportReport>("/api/admin/settings/playlist-export/run", "POST");
    exportingPlaylists = false;
    lastExport = result?.data ?? null;
  }

  async function setAutoExport(pl: Playlist, enabled: boolean) {
    const { result, error } = await sendJson(`/api/playlists/${pl.id}/auto-export`, "PUT", { enabled });
    if (error || !result?.valid) toasts.push({ type: "error", title: pl.name, message: premiereErreur(result, error) });
    await invalidateAll();
  }

  const exportSummary = $derived.by(() => {
    if (!lastExport) return "";
    const r = lastExport;
    if (r.no_dir) return $t("msg.choisissez_d_abord_un_dossier");
    let text = $t("playlist_export.done").replace("{n}", String(r.playlists)).replace("{w}", String(r.written)).replace("{t}", r.tracks.toLocaleString($lang));
    if (r.errors.length) text += " · " + r.errors[0];
    return text;
  });

  // ─── Sauvegarde : réglages, profils, playlists et titres aimés (fichier JSON) ───
  let exporting = $state(false);
  let importFile = $state<File | null>(null);
  let importReport = $state<ImportReport | null>(null);
  let importing = $state(false);
  let replaceExisting = $state(false);
  let fichierImport: HTMLInputElement | undefined = $state();

  /** Le nom proposé porte la date : deux sauvegardes du même nom finissent par s'écraser. */
  async function handleExport() {
    exporting = true;
    try {
      const res = await apiFetch("/api/admin/export");
      if (!res.ok) throw new Error();
      const url = URL.createObjectURL(await res.blob());
      const a = Object.assign(document.createElement("a"), { href: url, download: `rustmusic-${new Date().toISOString().slice(0, 10)}.json` });
      a.click();
      URL.revokeObjectURL(url);
      toasts.push({ type: "success", title: $t("settings.export_done") });
    } catch {
      toasts.push({ type: "error", title: $t("settings.export_failed") });
    } finally {
      exporting = false;
    }
  }

  async function sendImport(step: "preview" | "import"): Promise<ImportReport | null> {
    if (!importFile) return null;
    const body = new FormData();
    body.append("options", JSON.stringify({ settings: true, playlists: true, liked: true, replace_existing: replaceExisting }));
    body.append("file", importFile);
    const { result, error } = await sendJson<ImportReport>(`/api/admin/export/${step}`, "POST", body);
    if (error || !result?.valid || !result.data) {
      toasts.push({ type: "error", title: step === "preview" ? $t("settings.import_rejected") : $t("settings.import_failed"), message: premiereErreur(result, error) });
      return null;
    }
    return result.data;
  }

  /** L'aperçu et l'import passent par le même code côté serveur, une fois à blanc puis pour de bon. */
  async function handleImportPick(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    importFile = input.files?.[0] ?? null;
    input.value = "";
    if (!importFile) return;
    importing = true;
    replaceExisting = false;
    importReport = await sendImport("preview");
    importing = false;
  }

  async function handleImportConfirm() {
    importing = true;
    const bilan = await sendImport("import");
    importing = false;
    if (!bilan) return;
    importReport = null;
    importFile = null;
    // Les réglages viennent d'être réécrits : l'interface les relit
    await settingsStore.reload();
    await invalidateAll();
    const manquants = bilan.tracks_missing;
    toasts.push({
      type: manquants > 0 ? "info" : "success",
      title: $t("settings.import_done"),
      message: [
        nb(bilan.playlists_created + bilan.playlists_replaced, "settings.backup_playlists"),
        nb(bilan.tracks_matched_by_path + bilan.tracks_matched_by_tags, "settings.import_done_found"),
        ...(manquants > 0 ? [nb(manquants, "settings.import_done_missing")] : []),
      ].join(", "),
    });
  }

  // ─── Données du serveur ───
  type ServerInfo = { data_dir: string | null; database_size: number; pending_reset: boolean };
  let serveur = $state<ServerInfo | null>(null);
  let copie = $state(false);
  let resetOuvert = $state(false);
  let resetPassword = $state("");
  let resetErreur = $state<string | null>(null);

  async function copierDossier() {
    if (!serveur?.data_dir) return;
    try {
      await navigator.clipboard.writeText(serveur.data_dir);
      copie = true;
      setTimeout(() => (copie = false), 1500);
    } catch {
      // presse-papiers refusé : le chemin reste affiché
    }
  }

  async function reset() {
    if (!resetPassword) return;
    resetErreur = null;
    const { result, error } = await sendJson<{ backup: string }>("/api/admin/server/reset", "POST", { password: resetPassword });
    resetPassword = "";
    if (error || !result?.valid) {
      resetErreur = premiereErreur(result, error);
      return;
    }
    resetOuvert = false;
    if (serveur) serveur = { ...serveur, pending_reset: true };
  }

  async function cancelReset() {
    await sendOrToast("/api/admin/server/reset", "DELETE");
    if (serveur) serveur = { ...serveur, pending_reset: false };
  }

  onMount(async () => {
    if (!admin) return;
    artistCheck.init();
    const [artist, exp, info] = await Promise.all([
      sendJson<{ auto: boolean }>("/api/libraries/artists/auto"),
      sendJson<ExportSettings>("/api/admin/settings/playlist-export"),
      sendJson<ServerInfo>("/api/admin/server"),
    ]);
    artistAuto = artist.result?.valid ? !!artist.result.data?.auto : null;
    exportSettings = exp.result?.data ?? { dir: "", format: "m3u8", relative: true };
    serveur = info.result?.data ?? null;
  });
</script>

<!-- ─── Bibliothèques ─── -->
<OptionGroup foldKey="settings.storage_libraries_group" title={$t("settings.storage_libraries_group")} hint={$t("settings.storage_libraries_group_hint")}>
  <OptionItem title={$t("settings.rescan_library")} desc={$t("settings.rescan_library_desc")} keywords="scan">
    <GhostButton icon="material-symbols:sync-rounded" label={$t("settings.rescan_btn")} busy={rescanning} disabled={!libraries.length} onclick={handleRescan} />
  </OptionItem>
  {#if admin}
    <OptionItem title={$t("settings.storage_artist_images")} desc={$t("settings.storage_artist_images_desc")} keywords="deezer portrait">
      <GhostButton icon="material-symbols:download-rounded" label={fetchingImages ? $t("common.fetching") : $t("common.fetch")} busy={fetchingImages} onclick={handleFetchArtistImages} />
    </OptionItem>
  {/if}
  <OptionItem title={$t("settings.album_covers")} desc={$t("settings.album_covers_desc")} keywords="deezer pochette">
    <GhostButton icon="material-symbols:download-rounded" label={fetchingCovers ? $t("common.fetching") : $t("common.fetch")} busy={fetchingCovers} disabled={!libraries.length} onclick={handleFetchAlbumCovers} />
  </OptionItem>
  {#if admin}
    <OptionItem title={$t("settings.clean_images")} desc={$t("settings.clean_images_desc")} keywords="cache images pochettes portraits espace">
      <GhostButton icon="material-symbols:cleaning-services-outline-rounded" label={$t("settings.clean_images_btn")} busy={cleaningImages} onclick={handleCleanImages} />
    </OptionItem>
  {/if}
  <OptionItem title={$t("settings.repair_links")} desc={$t("settings.repair_links_desc")} keywords="feat artistes">
    <GhostButton icon="material-symbols:link-rounded" label={$t("settings.repair_links_btn")} busy={repairingLinks} disabled={!libraries.length} onclick={handleRepairArtistLinks} />
  </OptionItem>
</OptionGroup>

{#if admin}
  <!-- ─── Artistes multiples ─── -->
  <OptionGroup foldKey="settings.artist_split_group" title={$t("artist_split.title")} hint={$t("artist_split.group_hint")}>
    <OptionItem title={$t("artist_split.check_now")} keywords="artistes multiples virgule musicbrainz feat séparer"
                desc={$artistCheck.running
                  ? $t("artist_split.progress").replace("{done}", String($artistCheck.done)).replace("{total}", String($artistCheck.total)) + ($artistCheck.current ? ` · ${$artistCheck.current}` : "")
                  : $t("artist_split.check_now_desc")}>
      <GhostButton icon="material-symbols:group-search-rounded" label={$t("artist_split.check_btn")} onclick={() => artistCheck.start()} />
    </OptionItem>
    {#if artistAuto !== null}
      <OptionItem title={$t("artist_split.auto")} desc={$t("artist_split.auto_desc")} keywords="artistes musicbrainz scan automatique" onclick={toggleArtistAuto}>
        <ToggleSwitch checked={artistAuto} label={$t("artist_split.auto")} onclick={toggleArtistAuto} />
      </OptionItem>
    {/if}
    <OptionItem title={$t("artist_split.review")} desc={$t("artist_split.review_desc")} keywords="artistes annuler corrections">
      <GhostButton icon="lucide:undo-2" label={$t("artist_split.review_btn")} onclick={() => openArtistReport()} />
    </OptionItem>
  </OptionGroup>
{/if}

<!-- ─── Export automatique des playlists (clé USB, téléphone) ─── -->
<OptionGroup foldKey="settings.playlist_export_group" title={$t("playlist_export.title")} hint={$t("playlist_export.hint")}>
  {#if admin && exportSettings}
    <!-- Un dossier sur la machine du serveur (partage réseau, NAS) : on le saisit, il n'y a pas de sélecteur. -->
    <OptionItem title={$t("playlist_export.dir")} keywords="m3u m3u8 export playlist dossier nas"
                desc={exportErreur ?? (exportSettings.dir ? $t("server.settings_export_dir_desc") : $t("playlist_export.dir_none"))}>
      <TextField value={exportSettings.dir} label={$t("playlist_export.dir")} class="w-64 max-sm:w-44" mono
                 onchange={(v) => v.trim() !== exportSettings?.dir && saveExport({ dir: v.trim() })} />
    </OptionItem>
    <OptionItem title={$t("playlist_export.format")} desc={$t("playlist_export.format_desc")} keywords="m3u m3u8 format">
      <SegmentedControl value={exportSettings.format} label={$t("playlist_export.format")}
                        options={[{ value: "m3u8", label: ".m3u8" }, { value: "m3u", label: ".m3u" }]}
                        onchange={(v) => saveExport({ format: v as "m3u8" | "m3u" })} />
    </OptionItem>
    <OptionItem title={$t("playlist_export.relative")} desc={$t("playlist_export.relative_desc")} keywords="chemins relatifs android"
                onclick={() => saveExport({ relative: !exportSettings?.relative })}>
      <ToggleSwitch checked={exportSettings.relative} label={$t("playlist_export.relative")} onclick={() => saveExport({ relative: !exportSettings?.relative })} />
    </OptionItem>
  {/if}
  {#each exportable as pl (pl.id)}
    <OptionItem title={pl.name} keywords="export m3u playlist {pl.name}"
                desc={$t(pl.auto_export ? "playlist_export.row_on" : "playlist_export.row_off")}
                onclick={() => setAutoExport(pl, !pl.auto_export)}>
      {#snippet lead()}<Icon icon={pl.is_smart ? "lucide:sparkles" : (pl.icon || "lucide:list-music")} width="18" style="color: {pl.color}" />{/snippet}
      <ToggleSwitch checked={!!pl.auto_export} label={pl.name} onclick={() => setAutoExport(pl, !pl.auto_export)} />
    </OptionItem>
  {:else}
    <OptionItem title={$t("playlist_export.no_playlist")} desc={$t("playlist_export.no_playlist_desc")} />
  {/each}
  {#if admin && exportSettings}
    <OptionItem title={$t("playlist_export.now")} keywords="exporter maintenant m3u"
                desc={exportSummary || (exported.length
                  ? $t("playlist_export.marked").replace("{n}", String(exported.length)).replace("{names}", exported.slice(0, 3).map((p) => p.name).join(", ") + (exported.length > 3 ? "…" : ""))
                  : $t(exportSettings.dir ? "playlist_export.none_marked" : "playlist_export.choose_first"))}>
      <GhostButton icon="material-symbols:sync-saved-locally-outline-rounded" label={$t("playlist_export.now_btn")} busy={exportingPlaylists}
                   disabled={!exported.length || !exportSettings.dir} onclick={exportNow} />
    </OptionItem>
  {:else if !admin}
    <OptionBlock keywords="export dossier administrateur" class="flex gap-3 px-5 py-4 text-[13px] text-(--rg-mu)">
      <Icon icon="material-symbols:info-outline-rounded" width="18" class="shrink-0" />{$t("server.settings_export_admin_note")}
    </OptionBlock>
  {/if}
</OptionGroup>

{#if admin}
  <!-- ─── Sauvegarde ─── -->
  <OptionGroup foldKey="settings.backup_group" title={$t("settings.backup_group")} hint={$t("settings.backup_group_hint")}>
    <OptionItem title={$t("settings.export_title")} desc={$t("settings.export_desc")} keywords="json sauvegarde">
      <GhostButton icon="material-symbols:download-rounded" label={exporting ? $t("settings.export_running") : $t("settings.export_btn")} busy={exporting} onclick={handleExport} />
    </OptionItem>
    <OptionItem title={$t("settings.import_title")} desc={$t("settings.import_desc")} keywords="json restaurer">
      <input bind:this={fichierImport} type="file" accept=".json,application/json" class="hidden" onchange={handleImportPick} />
      <GhostButton icon="material-symbols:upload-rounded" label={importing && !importReport ? $t("settings.import_reading") : $t("settings.import_btn")}
                   busy={importing && !importReport} onclick={() => fichierImport?.click()} />
    </OptionItem>
    <OptionItem title={$t("server.backups")} desc={$t("server.settings_backups_link_desc")} keywords="sauvegarde base restaurer">
      <a href="/account/settings/backups" class="shrink-0 h-8 px-3 flex items-center gap-1.5 rounded-lg border border-(--rg-off) hover:border-(--rg-bd2) text-[13px] font-semibold text-(--rg-tx2) hover:text-(--rg-tx)">
        <Icon icon="material-symbols:settings-backup-restore-rounded" width="17" />{$t("settings.open_btn")}
      </a>
    </OptionItem>
  </OptionGroup>

  <!-- ─── Données ─── -->
  <OptionGroup foldKey="settings.data_group" title={$t("settings.data_group")} hint={$t("settings.data_group_hint")}>
    {#if serveur}
      <OptionItem title={$t("settings.open_data_folder")} desc={$t("server.settings_data_dir_desc", { size: formatSize(serveur.database_size) })} value={serveur.data_dir ?? "—"} keywords="dossier base covers">
        <GhostButton icon={copie ? "material-symbols:check-rounded" : "material-symbols:content-copy-outline-rounded"}
                     label={copie ? $t("settings.dlna_copied") : $t("server.settings_copy_path")} disabled={!serveur.data_dir} onclick={copierDossier} />
      </OptionItem>
    {/if}
    {#if serveur?.pending_reset}
      <OptionBlock keywords={$t("settings.reset")} class="flex items-center gap-3 px-5 py-4 text-[13px] text-red-600 dark:text-red-400">
        <Icon icon="material-symbols:warning-outline-rounded" width="18" class="shrink-0" />
        <span class="flex-1">{$t("ui.reinitialisation_programmee_au_prochain")}</span>
        <GhostButton label={$t("common.cancel")} onclick={cancelReset} />
      </OptionBlock>
    {:else}
      <OptionItem title={$t("settings.reset")} desc={$t("ui.efface_comptes_bibliotheques_playlists_e")} keywords="effacer supprimer réinitialiser">
        <GhostButton icon="material-symbols:delete-outline-rounded" label={resetOuvert ? $t("common.cancel") : $t("settings.reset_btn")} danger={!resetOuvert}
                     onclick={() => { resetOuvert = !resetOuvert; resetErreur = null; }} />
      </OptionItem>
      {#if resetOuvert}
        <!-- Deux temps : le mot de passe du compte confirme, le serveur s'efface au prochain redémarrage. -->
        <OptionBlock keywords="" class="flex flex-col gap-2.5 px-5 pb-4">
          <p class="text-[13px] text-(--rg-mu)">{$t("msg.tout_effacer_au_prochain_redemarrage_com")}</p>
          <div class="flex flex-wrap items-center gap-2.5">
            <div class="flex-1 min-w-52">
              <FormInput id="reset_password" bind:value={resetPassword} password placeholder={$t("ui.votre_mot_de_passe")} invalid={!!resetErreur}
                         oninput={() => (resetErreur = null)} onenter={reset} />
            </div>
            <GhostButton icon="material-symbols:delete-forever-outline-rounded" label={$t("settings.reset_btn")} danger disabled={!resetPassword} onclick={reset} />
          </div>
          {#if resetErreur}<p class="text-xs text-red-600 dark:text-red-400">{resetErreur}</p>{/if}
        </OptionBlock>
      {/if}
    {/if}
  </OptionGroup>
{/if}

{#if importReport}
  <ImportPreviewPopin
    report={importReport}
    busy={importing}
    bind:replaceExisting
    onconfirm={handleImportConfirm}
    onclose={() => { importReport = null; importFile = null; }}
  />
{/if}
