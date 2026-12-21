<script lang="ts">
  // Gérer la bibliothèque (vue propre au serveur), au design du menu « Gérer » de la 0.4 :
  // en-tête d'état, actions riches (scan, pochettes, portraits, artistes, cache), dossiers
  // surveillés avec leur état, puis nom, défaut et suppression.
  import Icon from "@iconify/svelte";
  import { goto, invalidateAll } from "$app/navigation";
  import { t, tc, lang } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import Notice from "$lib/components/ui/alert/Notice.svelte";
  import Dialog from "$lib/components/ui/dialog/Dialog.svelte";
  import FolderExplorer from "$lib/components/install/FolderExplorer.svelte";
  import MenuAction from "$lib/components/ui/menu/MenuAction.svelte";
  import { libraryStore } from "$lib/stores/library/library.store";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { forgetLocations } from "$lib/utils/trackLocation";
  import { formatDateTime, ilYA, listenDuration } from "$lib/utils/date";
  import { formatSize } from "$lib/utils/format";
  import type { LibraryDir } from "$lib/types/response/library";

  let { data } = $props();

  const library = $derived(data.library);
  const isAdmin = $derived(data.me.user.role === "admin");
  const tasks = $derived($libraryStore.tasks);

  // Modifiable dans le champ ; une autre bibliothèque reprend son nom.
  let name = $derived(data.library.name);

  let errors = $state<Record<string, string>>({});
  let notice = $state<{ error: string | null; success: string | null }>({ error: null, success: null });
  let showExplorer = $state(false);
  let busy = $state<string | null>(null);

  async function run(url: string, method: "POST" | "PUT" | "DELETE", body?: unknown, success?: string) {
    errors = {};
    const { result, error } = await sendJson<unknown>(url, method, body);
    if (error || !result) {
      notice = { error, success: null };
      return false;
    }
    if (!result.valid) {
      errors = result.errors;
      notice = { error: Object.values(result.errors)[0] ?? null, success: null };
      return false;
    }
    notice = { error: null, success: success ?? null };
    return true;
  }

  /** Une action longue : sa tuile tourne le temps de la requête. */
  async function task(id: string, action: () => Promise<unknown>) {
    if (busy) return;
    busy = id;
    try {
      await action();
    } finally {
      busy = null;
    }
  }

  async function rename(event: SubmitEvent) {
    event.preventDefault();
    if (await run(`/api/libraries/${library.id}`, "PUT", { name }, $t("server.lib_name_saved"))) await invalidateAll();
  }

  const scan = () => task("scan", async () => {
    if (await run(`/api/libraries/${library.id}/scan`, "POST", undefined, $t("server.lib_scan_started"))) {
      // Un scan renumérote : les liens mis en cache peuvent ne plus exister.
      forgetLocations();
      libraryStore.refresh();
    }
  });

  const scanDir = (dir: LibraryDir) => task(`dir:${dir.id}`, async () => {
    if (await run(`/api/libraries/${library.id}/dirs/${dir.id}/scan`, "POST", undefined, $t("server.lib_scan_started"))) libraryStore.refresh();
  });

  const covers = () => task("covers", async () => {
    if (await run(`/api/covers/libraries/${library.id}/fetch-all`, "POST", undefined, $t("server.lib_task_started"))) libraryStore.refresh();
  });
  const portraits = () => task("artists", async () => {
    if (await run("/api/covers/artists/fetch-all", "POST", undefined, $t("server.lib_task_started"))) libraryStore.refresh();
  });
  const repairArtists = () => task("repair", async () => {
    if (await run(`/api/libraries/${library.id}/repair-artists`, "POST", undefined, $t("server.lib_artists_repaired"))) await invalidateAll();
  });
  const cleanCache = () => task("clean", () => run("/api/covers/clean", "POST", undefined, $t("server.lib_cache_cleaned")));

  async function addDir(path: string) {
    showExplorer = false;
    if (await run(`/api/libraries/${library.id}/dirs`, "POST", { path }, $t("server.lib_dir_added"))) libraryStore.refresh();
  }

  function removeDir(id: string, path: string) {
    popinStore.open($t("mini.remove"), Dialog, {
      message: $t("msg.retirer_p0_ses_morceaux_quittent_la_bibl", { p0: path }),
      confirmText: $t("mini.remove"),
      cancelText: $t("common.cancel"),
      variant: "danger",
      onConfirm: async () => {
        if (await run(`/api/libraries/${library.id}/dirs/${id}`, "DELETE")) await invalidateAll();
      },
    });
  }

  async function setDefault() {
    if (await run(`/api/libraries/${library.id}/default`, "PUT", undefined, $t("server.lib_default_set"))) await invalidateAll();
  }

  function remove() {
    const lib = library;
    popinStore.open($t("library_head.delete"), Dialog, {
      message: $t("library_head.delete_confirm", { name: lib.name }),
      confirmText: $t("common.delete"),
      cancelText: $t("common.cancel"),
      variant: "danger",
      onConfirm: async () => {
        if (await run(`/api/libraries/${lib.id}`, "DELETE")) {
          await invalidateAll();
          await goto("/account");
        }
      },
    });
  }

  const progress = $derived.by(() => {
    const p = tasks?.["import-progress"];
    const r = tasks?.["rescan-progress"];
    if (!tasks?.running) return null;
    if (r && r.library_id === library.id) return { current: r.current, total: r.total };
    if (p && p.library_id === library.id) return { current: p.current, total: p.total };
    return { current: 0, total: 0 };
  });

  // L'état de la bibliothèque, comme la pastille du menu « Gérer » de la 0.4.
  const etat = $derived(
    progress || data.dirs.some((d) => d.scan_status === "scanning") ? "scanning" : data.dirs.some((d) => d.scan_status === "error" || d.scan_status === "unavailable") ? "error" : "ok",
  );
  const taille = $derived(data.dirs.reduce((s, d) => s + (d.total_size ?? 0), 0));
  const tr = (key: string) => $t(key);
  const n = (v: number) => v.toLocaleString($lang);
  const carte = "rounded-2xl border bg-(--rg-carte) border-(--rg-bd) overflow-hidden";
  const surtitre = "px-4 pt-4 pb-1 text-[11px] font-bold uppercase tracking-widest text-(--rg-mu)";
</script>

<div class="h-full overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-4 md:pr-14 pt-3 pb-16">
  <div class="flex flex-col gap-6 max-w-4xl">
    <!-- ─── La bibliothèque, son emplacement et son état ─── -->
    <div class="{carte} flex flex-wrap items-center gap-4 p-4 bg-linear-135 from-(--rg-g)/10 to-transparent to-70%">
      <span class="w-12 h-12 shrink-0 rounded-xl border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
        <Icon icon="material-symbols:library-music-outline-rounded" width="24" />
      </span>
      <span class="flex-1 min-w-48">
        <span class="block truncate text-lg font-extrabold text-(--rg-tx)">{library.name}</span>
        <span class="block mt-0.5 truncate font-mono text-[12px] text-(--rg-mu)" title={data.dirs.map((d) => d.path).join("\n")}>
          {data.dirs.length === 1 ? data.dirs[0].path : data.dirs.length > 1 ? $tc(data.dirs.length, "library_head.dirs_one", "library_head.dirs_n", { n: data.dirs.length }) : ""}
        </span>
      </span>
      <span class="shrink-0 flex items-center gap-1.5 px-2.5 py-1 rounded-[10px] text-[12px] font-semibold whitespace-nowrap
                   {etat === 'scanning' ? 'bg-(--rg-ambg) text-(--rg-am)' : etat === 'error' ? 'bg-red-500/10 text-red-600 dark:text-red-400' : 'bg-(--rg-g)/10 text-(--rg-gtx)'}">
        <span class="w-1.5 h-1.5 rounded-full bg-current shadow-[0_0_6px_currentColor] {etat === 'scanning' ? 'animate-pulse' : ''}"></span>
        {$t(etat === "scanning" ? "library_head.status_scanning" : etat === "error" ? "library_head.status_error" : "library_head.status_ok")}
      </span>
    </div>

    {#if data.stats}
      <div class="grid grid-cols-2 md:grid-cols-4 gap-3">
        {#each [
          { icon: "material-symbols:music-note-rounded", label: $t("stats.tracks"), value: n(data.stats.total_tracks) },
          { icon: "material-symbols:album-outline-rounded", label: $t("stats.albums"), value: n(data.stats.total_albums) },
          { icon: "material-symbols:schedule-outline-rounded", label: $t("stats.total_duration"), value: listenDuration(data.stats.total_duration_sec, tr) },
          { icon: "material-symbols:hard-drive-outline-rounded", label: $t("stats.size"), value: formatSize(data.stats.total_size_bytes) },
        ] as stat (stat.label)}
          <div class="flex items-center gap-3 p-4 rounded-2xl border bg-(--rg-carte) border-(--rg-bd)">
            <span class="w-10 h-10 rounded-[10px] border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)"><Icon icon={stat.icon} width="19" /></span>
            <div class="min-w-0"><p class="text-lg font-extrabold tabular-nums text-(--rg-tx) truncate">{stat.value}</p><p class="text-[11px] text-(--rg-mu)">{stat.label}</p></div>
          </div>
        {/each}
      </div>
    {/if}

    <Notice error={notice.error} success={notice.success} />

    <!-- ─── Scan et entretien ─── -->
    <section class={carte}>
      <p class={surtitre}>{$t("ui.scan")}</p>
      <p class="px-4 text-[12.5px] text-(--rg-mu2)">{$t("server.last_scan_desc", { date: formatDateTime(data.lastScan) })}</p>
      {#if progress}
        <div class="px-4 pt-3">
          <div class="h-2 rounded-full overflow-hidden bg-(--rg-s2)">
            <div class="h-full bg-(--rg-g) transition-all" style="width: {progress.total ? (progress.current * 100) / progress.total : 5}%"></div>
          </div>
          <div class="mt-1.5 flex items-center gap-3">
            <p class="flex-1 font-mono text-xs text-(--rg-mu)">{progress.current} / {progress.total || "…"}</p>
            <button type="button" onclick={() => sendJson("/api/libraries/scan/cancel", "POST")}
                    class="h-7 px-2.5 rounded-lg flex items-center gap-1 text-[12px] font-semibold cursor-pointer text-red-600 dark:text-red-400 hover:bg-red-500/10">
              <Icon icon="material-symbols:stop-rounded" width="16" />{$t("folders_popin.stop")}
            </button>
          </div>
        </div>
      {/if}
      <div class="p-1.5">
        <MenuAction icon="material-symbols:sync-rounded" title={$t("library_head.rescan")} description={$t("library_head.rescan_desc")}
                    tourne={busy === "scan" || !!progress} disabled={!!progress} onclick={scan} />
        <MenuAction icon="material-symbols:image-search-rounded" title={$t("library_head.covers")} description={$t("library_head.covers_desc")}
                    tourne={busy === "covers"} onclick={covers} />
        {#if isAdmin}
          <!-- Portraits, liens d'artistes et cache d'images sont communs à tout le serveur. -->
          <MenuAction icon="material-symbols:person-outline-rounded" title={$t("library_head.artist_images")} description={$t("library_head.artist_images_desc")}
                      tourne={busy === "artists"} onclick={portraits} />
          <MenuAction icon="material-symbols:group-search-rounded" title={$t("server.lib_repair_artists")} description={$t("server.lib_repair_artists_desc")}
                      tourne={busy === "repair"} onclick={repairArtists} />
          <MenuAction icon="material-symbols:cleaning-services-outline-rounded" title={$t("server.lib_clean_cache")} description={$t("server.lib_clean_cache_desc")}
                      tourne={busy === "clean"} onclick={cleanCache} />
        {/if}
      </div>
    </section>

    <!-- ─── Dossiers surveillés ─── -->
    <section class={carte}>
      <p class={surtitre}>{$t("library_head.folders")}</p>
      <p class="px-4 text-[12.5px] text-(--rg-mu2)">
        {[$tc(data.dirs.length, "library_head.dirs_one", "library_head.dirs_n", { n: data.dirs.length }), taille ? formatSize(taille) : ""].filter(Boolean).join(" · ")}
      </p>
      <ul class="flex flex-col p-1.5">
        {#each data.dirs as dir (dir.id)}
          {@const horsLigne = dir.scan_status === "unavailable" || (dir.scan_status === "error" && dir.scan_error === "unavailable")}
          <li class="group flex items-center gap-3 p-2 rounded-[10px] hover:bg-(--rg-s2) dark:hover:bg-white/5">
            <span class="w-9 h-9 shrink-0 rounded-[9px] border flex items-center justify-center
                         {horsLigne ? 'bg-red-500/8 border-red-500/20 text-red-600 dark:text-red-400' : 'bg-(--rg-ambg) border-(--rg-ambd) text-(--rg-am)'}">
              <Icon icon={horsLigne ? "material-symbols:folder-off-outline-rounded" : "material-symbols:folder-outline-rounded"} width="19" />
            </span>
            <span class="flex-1 min-w-0">
              <span class="block truncate font-mono text-[12.5px] text-(--rg-tx)" title={dir.path}>{dir.path}</span>
              <span class="block mt-0.5 text-[11.5px] text-(--rg-mu)">
                {n(dir.total_files ?? 0)} {$tc(dir.total_files ?? 0, "library_head.files_one", "library_head.files_n")}
                · {formatSize(dir.total_size)}
                · {horsLigne ? $t("library_head.status_unavailable") : dir.last_scan_at ? ilYA(dir.last_scan_at, $lang, "short") : $t("library_head.status_ok")}
              </span>
            </span>
            <button type="button" onclick={() => scanDir(dir)} disabled={!!busy || !!progress} title={$t("library_head.rescan")} aria-label={$t("library_head.rescan")}
                    class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center cursor-pointer text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-carte) disabled:opacity-40 disabled:cursor-default">
              <Icon icon="material-symbols:sync-rounded" width="18" class={busy === `dir:${dir.id}` ? "animate-spin" : ""} />
            </button>
            {#if isAdmin}
              <button type="button" onclick={() => removeDir(dir.id, dir.path)} title={$t("mini.remove")} aria-label={$t("mini.remove")}
                      class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center cursor-pointer text-(--rg-mu) hover:text-red-600 dark:hover:text-red-400 hover:bg-red-500/10">
                <Icon icon="material-symbols:delete-outline-rounded" width="18" />
              </button>
            {/if}
          </li>
        {:else}
          <li class="px-2 py-4 text-[13px] text-(--rg-mu)">{$t("common.no_imported_folder")}</li>
        {/each}
      </ul>

      {#if isAdmin}
        <div class="px-3 pb-3">
          {#if showExplorer}
            <div class="h-72 rounded-xl border border-(--rg-bd) overflow-hidden mb-2">
              <FolderExplorer endpoint="/api/admin/browse" onadd={addDir} />
            </div>
            <button type="button" onclick={() => (showExplorer = false)}
                    class="h-8.5 px-3 rounded-[10px] text-[13px] font-semibold cursor-pointer text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)">{$t("common.cancel")}</button>
          {:else}
            <button type="button" onclick={() => (showExplorer = true)}
                    class="h-10 pl-3 pr-4 rounded-[10px] flex items-center gap-2 text-sm font-bold whitespace-nowrap cursor-pointer transition-colors bg-(--rg-g) text-(--rg-on-g) hover:brightness-110">
              <Icon icon="material-symbols:add-rounded" width="20" />{$t("library_head.add_folder")}
            </button>
          {/if}
        </div>
      {/if}
    </section>

    <!-- ─── Nom, défaut, suppression ─── -->
    <section class={carte}>
      <p class={surtitre}>{$t("library_head.manage_title")}</p>
      <form class="flex flex-wrap items-start gap-2 px-4 pt-2 pb-3" onsubmit={rename} novalidate>
        <label class="flex-1 min-w-56">
          <span class="sr-only">{$t("forms.name")}</span>
          <span class="rg-field h-10 flex items-center gap-2 px-3 rounded-[10px] border bg-(--rg-champ) border-(--rg-bd) hover:border-(--rg-bd2)">
            <Icon icon="material-symbols:edit-outline-rounded" width="18" class="shrink-0 text-(--rg-mu)" />
            <input name="name" bind:value={name} placeholder={$t("forms.name")}
                   class="flex-1 min-w-0 p-0 bg-transparent border-0 outline-0 focus:ring-0 text-sm text-(--rg-tx) placeholder:text-(--rg-ph)" />
          </span>
          {#if errors.name}<span class="block mt-1 text-[12px] text-red-500">{errors.name}</span>{/if}
        </label>
        <button type="submit" class="h-10 px-4 rounded-[10px] flex items-center gap-2 text-sm font-bold cursor-pointer bg-(--rg-g) text-(--rg-on-g) hover:brightness-110">
          <Icon icon="material-symbols:check-rounded" width="19" />{$t("ui.enregistrer")}
        </button>
      </form>
      <div class="p-1.5 border-t border-(--rg-bd)">
        {#if !library.is_default}
          <MenuAction icon="material-symbols:keep-outline-rounded" title={$t("selector.set_default")} description={$t("selector.default_hint")} onclick={setDefault} />
        {/if}
        <MenuAction icon="material-symbols:delete-outline-rounded" title={$t("library_head.delete")} description={$t("library_head.delete_desc")} danger onclick={remove} />
      </div>
    </section>
  </div>
</div>
