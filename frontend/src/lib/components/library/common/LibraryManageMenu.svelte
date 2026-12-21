<script lang="ts">
  // Contenu du menu « Gérer » d'une bibliothèque (0.4) : scan, dossiers, pochettes,
  // portraits, artistes multiples, nom, défaut, suppression. Le serveur y ajoute ses
  // vues propres (statistiques, gestion des dossiers) ; ajouter des fichiers depuis
  // le disque de l'appareil n'a pas de sens ici, la musique est sur le serveur.
  import { goto, invalidateAll } from "$app/navigation";
  import { page } from "$app/state";
  import Icon from "@iconify/svelte";
  import { t, tc, lang } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { formatSize, formatNumber } from "$lib/utils/format";
  import { forgetLocations } from "$lib/utils/trackLocation";
  import { libraryStore } from "$lib/stores/library/library.store";
  import { artistCheck } from "$lib/stores/library/artistCheck.store";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { foundPlaylists } from "$lib/stores/playlist/foundPlaylists.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import MenuAction from "$lib/components/ui/menu/MenuAction.svelte";
  import Dialog from "$lib/components/ui/dialog/Dialog.svelte";
  import RenameLibraryPopin from "$lib/components/library/common/popin/RenameLibraryPopin.svelte";
  import type { AlbumListRow, Library, LibraryDir } from "$lib/types/response/library";

  let { library, dirs, onclose }: { library: Library; dirs: LibraryDir[]; onclose: () => void } = $props();

  const id = $derived(library.id);
  const isAdmin = $derived(page.data.me?.user.role === "admin");
  const tasks = $derived($libraryStore.tasks);

  // Tâches du serveur, lues dans son suivi (GET /api/libraries/tasks) : un scan lancé
  // d'ailleurs (autre appareil, barre latérale) se voit aussi.
  const scanEnCours = $derived(
    !!tasks?.running && [tasks["import-progress"], tasks["rescan-progress"], tasks["rescan-start"]].some((e) => e?.library_id === id),
  );
  const pochettesEnCours = $derived(!!tasks?.["album-cover-progress"] && tasks["album-cover-progress"].current < tasks["album-cover-progress"].total);
  const portraitsEnCours = $derived(!!tasks?.["artist-image-progress"] && tasks["artist-image-progress"].current < tasks["artist-image-progress"].total);
  const pct = (p?: { current: number; total: number }) => (p && p.total > 0 ? Math.min(100, Math.round((p.current * 100) / p.total)) : undefined);
  // Vérification des artistes multiples : son avancement en direct (artistCheck suit les tâches du serveur).
  const verification = $derived($artistCheck.running && $artistCheck.total > 1 ? { done: $artistCheck.done, total: $artistCheck.total } : undefined);

  const taille = $derived(dirs.reduce((s, d) => s + (d.total_size ?? 0), 0));
  const etat = $derived(scanEnCours ? "scanning" : dirs.some((d) => d.scan_status === "error" || d.scan_status === "unavailable") ? "error" : "ok");

  // Albums sans pochette : comptés à l'ouverture du menu (la 0.4 les avait déjà en mémoire).
  let sansPochette = $state<number | null>(null);
  $effect(() => {
    const cible = id;
    sendJson<AlbumListRow[]>(`/api/libraries/${cible}/albums?missing_cover=true`).then(({ result }) => {
      if (cible === id) sansPochette = result?.data?.length ?? null;
    });
  });

  // Playlists trouvées pendant l'analyse, encore à choisir : l'entrée n'existe que s'il y en a.
  let listesTrouvees = $state(0);
  $effect(() => {
    const cible = id;
    sendJson<number>(`/api/found-playlists/${cible}/count`).then(({ result }) => {
      if (cible === id) listesTrouvees = result?.data ?? 0;
    });
  });

  function openFound() {
    const cible = id;
    onclose();
    foundPlaylists.open(cible);
  }

  /** Une action du serveur ; son refus (403, validation) s'affiche en toast. */
  async function call(url: string, method: "POST" | "PUT" | "DELETE", titre: string): Promise<boolean> {
    const { result, error } = await sendJson(url, method);
    if (!result?.valid) {
      toasts.push({ type: "error", title: titre, message: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
      return false;
    }
    return true;
  }

  async function rescan() {
    onclose();
    if (!(await call(`/api/libraries/${id}/scan`, "POST", $t("library_head.rescan")))) return;
    // Un scan renumérote : les liens mis en cache peuvent ne plus mener nulle part.
    forgetLocations();
    libraryStore.refresh();
  }

  async function refreshCovers() {
    onclose();
    // Suivi rapproché : les pochettes apparaissent au fil de la recherche.
    if (await call(`/api/covers/libraries/${id}/fetch-all`, "POST", $t("library_head.covers"))) libraryStore.poke();
  }

  async function portraits() {
    onclose();
    if (await call("/api/covers/artists/fetch-all", "POST", $t("library_head.artist_images"))) libraryStore.poke();
  }

  /** La fenêtre de la 0.4 s'ouvre tout de suite : la vérification s'y suit en direct. */
  function checkArtists() {
    onclose();
    void artistCheck.start();
  }

  function go(href: string) {
    onclose();
    goto(href);
  }

  function rename() {
    const lib = library;
    onclose();
    popinStore.open($t("selector.rename_title"), RenameLibraryPopin, { library: lib }, { icon: "material-symbols:edit-outline-rounded" });
  }

  async function makeDefault() {
    onclose();
    if (await call(`/api/libraries/${id}/default`, "PUT", $t("selector.set_default"))) await invalidateAll();
  }

  function remove() {
    const lib = library;
    onclose();
    popinStore.open($t("library_head.delete"), Dialog, {
      message: $t("library_head.delete_confirm", { name: lib.name }),
      confirmText: $t("common.delete"),
      cancelText: $t("common.cancel"),
      variant: "danger",
      onConfirm: async () => {
        if (!(await call(`/api/libraries/${lib.id}`, "DELETE", $t("library_head.delete")))) return;
        forgetLocations();
        await invalidateAll();
        await goto("/account");
      },
    }, { icon: "material-symbols:delete-outline-rounded" });
  }

  const descDossiers = $derived(
    [$tc(dirs.length, "library_head.dirs_one", "library_head.dirs_n", { n: dirs.length }), taille ? formatSize(taille) : ""].filter(Boolean).join(" · "),
  );
  const descPochettes = $derived(
    sansPochette === null ? $t("library_head.covers_desc")
      : sansPochette === 0 ? $t("library_head.covers_ok")
      : $tc(sansPochette, "library_head.covers_missing_one", "library_head.covers_missing_n", { n: formatNumber(sansPochette) }),
  );
</script>

<!-- La bibliothèque, son emplacement et son état -->
<div class="flex items-center gap-3 px-3.5 pt-3.5 pb-3 border-b border-(--rg-bd) dark:border-[#262d29] bg-linear-135 from-(--rg-g)/10 to-transparent to-70%">
  <span class="w-9.5 h-9.5 shrink-0 rounded-[10px] border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
    <Icon icon="material-symbols:library-music-outline-rounded" width="20" />
  </span>
  <span class="flex-1 min-w-0">
    <span class="block truncate text-sm font-bold">{library.name}</span>
    <span class="block mt-0.5 truncate font-mono text-[11px] text-(--rg-mu)" title={dirs.map((d) => d.path).join("\n")}>
      {dirs.length === 1 ? dirs[0].path : dirs.length > 1 ? $tc(dirs.length, "library_head.dirs_one", "library_head.dirs_n", { n: dirs.length }) : ""}
    </span>
  </span>
  <span class="shrink-0 flex items-center gap-1.5 px-2 py-0.75 rounded-[10px] text-[11px] font-semibold whitespace-nowrap
               {etat === 'scanning' ? 'bg-(--rg-ambg) text-(--rg-am)' : etat === 'error' ? 'bg-red-500/10 text-red-600 dark:text-red-400' : 'bg-(--rg-g)/10 text-(--rg-gtx)'}">
    <span class="w-1.5 h-1.5 rounded-full bg-current shadow-[0_0_6px_currentColor] {etat === 'scanning' ? 'animate-pulse' : ''}"></span>
    {$t(etat === "scanning" ? "library_head.status_scanning" : etat === "error" ? "library_head.status_error" : "library_head.status_ok")}
  </span>
</div>

<div class="p-1.5">
  <MenuAction icon="material-symbols:sync-rounded" title={$t("library_head.rescan")} description={$t("library_head.rescan_desc")} tourne={scanEnCours} onclick={rescan} />
  <MenuAction icon="material-symbols:folder-open-outline-rounded" title={$t("library_head.folders")} description={descDossiers} fin="fleche" onclick={() => go(`/library/${id}/manage`)} />
  {#if listesTrouvees}
    <MenuAction icon="lucide:list-music" title={$t("found_playlists.menu")} description={$t("found_playlists.menu_sub")} fin={listesTrouvees} onclick={openFound} />
  {/if}
  <MenuAction icon="material-symbols:image-search-rounded" title={$t("library_head.covers")} description={descPochettes}
              fin={sansPochette ?? undefined} alerte={!!sansPochette} tourne={pochettesEnCours}
              progression={pct(tasks?.["album-cover-progress"])} onclick={refreshCovers} />
  {#if isAdmin}
    <MenuAction icon="material-symbols:person-outline-rounded" title={$t("library_head.artist_images")} description={$t("library_head.artist_images_desc")} tourne={portraitsEnCours}
                progression={pct(tasks?.["artist-image-progress"])} onclick={portraits} />
    <MenuAction icon="material-symbols:group-search-rounded" title={$t("artist_split.check_now")}
                description={verification ? $t("artist_split.progress", { done: verification.done, total: verification.total }) : $t("artist_split.menu_desc")}
                tourne={!!verification && verification.done < verification.total}
                progression={verification ? pct({ current: verification.done, total: verification.total }) : undefined} onclick={checkArtists} />
    <MenuAction icon="material-symbols:swap-vert-rounded" title={$t("library_head.import_export")} description={$t("library_head.import_export_desc")} fin="fleche"
                onclick={() => go("/account/settings/backups")} />
  {/if}
  <MenuAction icon="material-symbols:bar-chart-rounded" title={$t("stats.title")} description={$t("server.lib_stats_desc")} fin="fleche" onclick={() => go(`/library/${id}/stats`)} />
</div>

<div class="p-1.5 border-t border-(--rg-bd) dark:border-[#262d29]">
  <MenuAction icon="material-symbols:edit-outline-rounded" title={$t("selector.rename")} description={$t("selector.rename_desc")} onclick={rename} />
  {#if !library.is_default}
    <MenuAction icon="material-symbols:keep-outline-rounded" title={$t("selector.set_default")} description={$t("selector.default_hint")} onclick={makeDefault} />
  {/if}
</div>

<div class="p-1.5 border-t border-(--rg-bd) dark:border-[#262d29]">
  <MenuAction icon="material-symbols:delete-outline-rounded" title={$t("library_head.delete")} description={$t("library_head.delete_desc")} danger onclick={remove} />
</div>
