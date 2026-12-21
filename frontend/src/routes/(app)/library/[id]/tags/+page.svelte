<script lang="ts">
  // Atelier de tags au design de la 0.4 : un tableau pour repérer et corriger en place,
  // des menus Tags / Fichiers, les points à vérifier, et rien d'écrit avant « Écrire ».
  // Les outils sont ceux du serveur : numérotation, nettoyage, source en ligne,
  // renommage, « tout modifier » (TagEditor), journal des lots, écriture par lot suivie.
  import Icon from "@iconify/svelte";
  import { tick } from "svelte";
  import { slide } from "svelte/transition";
  import { goto, invalidate, invalidateAll, beforeNavigate } from "$app/navigation";
  import { t, tc } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import Menu from "$lib/components/ui/menu/Menu.svelte";
  import MenuAction from "$lib/components/ui/menu/MenuAction.svelte";
  import TagEditor from "$lib/components/tags/TagEditor.svelte";
  import MetadataMatch from "$lib/components/tags/MetadataMatch.svelte";
  import RenamePanel from "$lib/components/tags/RenamePanel.svelte";
  import BatchJournal from "$lib/components/tags/BatchJournal.svelte";
  import TagAuditView, { type AuditGroup } from "$lib/components/library/tags/TagAuditView.svelte";
  import { runBatch } from "$lib/components/tags/batch";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { tagWorkshop } from "$lib/stores/library/tagWorkshop.store";
  import { readStored } from "$lib/utils/storage";
  import type { TagField } from "$lib/types/response/tags";
  import type { LibraryDir } from "$lib/types/response/library";
  import { GUESS_FIELDS, guessTagsFromPath } from "$lib/utils/pathTags";
  import { fileLabel, filePath, isCueTrack } from "$lib/utils/trackPath";

  let { data } = $props();

  const libraryId = $derived(data.library.id);
  // Réécrire les fichiers du serveur est réservé aux administrateurs (règle du serveur)
  const isAdmin = $derived(data.me?.user.role === "admin");

  // ─── Colonnes (gardées d'une visite à l'autre, comme la 0.4) ───
  type Column = TagField | "file";
  const ALL_COLUMNS: Column[] = ["track_number", "title", "artist", "album", "album_artist", "disc_number", "year", "genre", "composer", "total_tracks", "total_discs", "comment", "file"];
  const DEFAULT: Column[] = ["track_number", "title", "artist", "album", "album_artist", "disc_number", "year", "genre"];
  const FIELDS: TagField[] = ["track_number", "title", "artist", "album", "album_artist", "disc_number", "year", "genre", "composer", "total_tracks", "total_discs", "comment"];
  const NARROW = new Set<Column>(["track_number", "disc_number", "total_tracks", "total_discs", "year"]);
  let shown = $state<Column[]>(readStored<Column[]>("atelier:colonnes:v2", DEFAULT).filter((c) => ALL_COLUMNS.includes(c)));
  $effect(() => {
    try { localStorage.setItem("atelier:colonnes:v2", JSON.stringify(shown)); } catch { /* préférence perdue */ }
  });
  const columns = $derived(ALL_COLUMNS.filter((c) => c === "title" || shown.includes(c)));
  const columnLabel = (c: Column) => (c === "file" ? $t("workshop.file") : c === "track_number" ? $t("workshop.col_track") : c === "total_tracks" ? $t("workshop.col_tracks") : c === "total_discs" ? $t("workshop.col_discs") : $t(`tags.${c}`));

  const RULES = [
    { id: "spaces", label: $t("clean.rule.spaces") },
    { id: "underscores", label: $t("clean.rule.underscores") },
    { id: "leading_number", label: $t("clean.rule.leading_number") },
    { id: "featuring", label: $t("clean.rule.featuring") },
    { id: "title_case", label: $t("clean.rule.title_case") },
  ];

  // ─── Lignes de travail ───
  type Values = Record<TagField, string>;
  type Row = { path: string; cover: string | null; readable: boolean; writable: boolean; values: Values; original: Values };

  const toValues = (tags: Record<string, unknown>) => Object.fromEntries(FIELDS.map((f) => [f, tags[f] == null ? "" : String(tags[f])])) as Values;

  let rows = $state<Row[]>([]);
  let selected = $state<Set<string>>(new Set());
  let undoStack = $state<Values[][]>([]);
  // Un nouveau jeu (après écriture, ou depuis l'inventaire) repart de zéro.
  $effect(() => {
    rows = data.tracks.map((tr) => ({ path: tr.path, cover: tr.cover, readable: tr.readable, writable: tr.writable && isAdmin, values: toValues(tr.tags), original: toValues(tr.tags) }));
    selected = new Set();
    undoStack = [];
  });

  const editable = $derived(rows.filter((r) => r.readable && r.writable));
  const dirty = (r: Row) => FIELDS.some((f) => r.values[f].trim() !== r.original[f].trim());
  const pending = $derived(rows.filter(dirty));
  const changes = $derived(pending.reduce((n, r) => n + FIELDS.filter((f) => r.values[f].trim() !== r.original[f].trim()).length, 0));
  /** Ce que vise un outil : la sélection, sinon tous les morceaux modifiables. */
  const scope = $derived(selected.size ? editable.filter((r) => selected.has(r.path)) : editable);

  // ─── Annuler : un instantané des valeurs avant chaque geste ───
  const snapshot = () => rows.map((r) => ({ ...r.values }));
  function remember(before: Values[] = snapshot()) {
    undoStack = [...undoStack.slice(-49), before];
  }
  function undo() {
    const last = undoStack.at(-1);
    if (!last) return;
    undoStack = undoStack.slice(0, -1);
    last.forEach((v, i) => rows[i] && (rows[i].values = { ...v }));
    say($t("workshop.undone"));
  }
  // Une saisie dans une cellule compte pour un geste, à la sortie du champ.
  let avantSaisie: Values[] | null = null;
  function focusCell() {
    avantSaisie = snapshot();
  }
  function blurCell() {
    if (avantSaisie && JSON.stringify(avantSaisie) !== JSON.stringify(snapshot())) remember(avantSaisie);
    avantSaisie = null;
  }

  // ─── Avis passagers (avec « Annuler ») ───
  let notice = $state<{ text: string; undoable: boolean; error?: boolean } | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string, undoable = false, error = false) {
    notice = { text, undoable, error };
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = null), undoable || error ? 4500 : 2600);
  }

  const plural = (n: number, one: string, many: string) => `${n} ${$tc(n, one, many, {}, true)}`;
  const tracksLabel = (n: number) => plural(n, "workshop.track_one", "workshop.track_many");
  const filesLabel = (n: number) => plural(n, "workshop.file_one", "workshop.file_many");

  // ─── Suggestions tirées des noms de fichiers et de dossiers ───
  // Les racines de la bibliothèque ne sont pas des noms d'artiste : on les écarte.
  let roots = $state<string[]>([]);
  $effect(() => {
    const id = libraryId;
    sendJson<LibraryDir[]>(`/api/libraries/${id}/dirs`).then(({ result }) => (roots = (result?.data ?? []).map((d) => d.path)));
  });
  const guesses = $derived(new Map(rows.map((r) => [r.path, guessTagsFromPath(r.path, roots)])));
  /** Ce que propose le chemin pour une cellule vide. */
  const suggestion = (r: Row, f: TagField) => (r.values[f].trim() === "" ? (guesses.get(r.path)?.[f as (typeof GUESS_FIELDS)[number]] ?? "") : "");
  const guessable = (r: Row) => GUESS_FIELDS.some((f) => suggestion(r, f) !== "");

  function fillFromPath() {
    const avant = snapshot();
    let v = 0;
    const touched = scope.filter((r) => {
      const fields = GUESS_FIELDS.filter((f) => suggestion(r, f) !== "");
      for (const f of fields) r.values[f] = suggestion(r, f);
      v += fields.length;
      return fields.length > 0;
    });
    if (v === 0) return say($t("workshop.nothing_to_guess"));
    remember(avant);
    say($t("workshop.completed", { v, n: filesLabel(touched.length) }), true);
  }

  // ─── Points à vérifier ───
  const FEAT = /\s(feat\.?|ft\.?|featuring)\s/i;
  const empty = (r: Row, f: TagField) => r.values[f].trim() === "";
  const incomplete = (r: Row) => empty(r, "title") || empty(r, "artist") || empty(r, "album");
  const hasIssue = (r: Row) => incomplete(r) || empty(r, "genre") || empty(r, "album_artist") || FEAT.test(r.values.artist);
  let onlyIssues = $state(false);
  const shownRows = $derived(onlyIssues ? rows.filter((r) => !r.readable || hasIssue(r)) : rows);
  const issueCount = $derived(editable.filter(hasIssue).length);
  const issues = $derived([
    { key: "guessable", n: editable.filter((r) => incomplete(r) && guessable(r)).length, action: "from_path" },
    { key: "essential", n: editable.filter(incomplete).length, action: "online" },
    { key: "genre", n: editable.filter((r) => empty(r, "genre")).length, action: "online" },
    { key: "album_artist", n: editable.filter((r) => empty(r, "album_artist")).length, action: "fill_album_artist" },
    { key: "featuring", n: editable.filter((r) => FEAT.test(r.values.artist)).length, action: "clean" },
  ].filter((i) => i.n > 0));

  // ─── En-tête : ce qu'on corrige, tel qu'on le verra après écriture ───
  const shared = (f: TagField) => {
    const values = new Set(rows.map((r) => r.values[f]).filter(Boolean));
    return values.size === 1 ? [...values][0] : null;
  };
  const headCover = $derived(rows.find((r) => r.cover)?.cover ?? null);
  const formats = $derived([...new Set(rows.map((r) => filePath(r.path).split(".").pop()?.toUpperCase() ?? ""))].filter(Boolean).join(", "));
  const titre = $derived(data.album?.title ?? data.label ?? $t("workshop.title"));

  // ─── Outils ───
  let rules = $state<string[]>(["spaces"]);
  let panel = $state<"match" | "rename" | "journal" | null>(null);
  let progress = $state<string | null>(null);
  let saving = $state(false);
  let tagsOpen = $state(false);
  let filesOpen = $state(false);
  let issuesOpen = $state(false);
  let columnsOpen = $state(false);

  function number() {
    const cibles = scope;
    if (cibles.length === 0) return;
    const avant = snapshot();
    // Dans l'ordre affiché, avec le total de pistes.
    const ordre = shownRows.filter((r) => cibles.includes(r));
    ordre.forEach((r, i) => {
      r.values.track_number = String(i + 1);
      r.values.total_tracks = String(ordre.length);
    });
    if (JSON.stringify(avant) === JSON.stringify(snapshot())) return say($t("workshop.already_numbered"));
    remember(avant);
    say($t("workshop.numbered", { n: ordre.length }), true);
  }

  async function clean() {
    const cibles = scope;
    const fields: TagField[] = ["title", "artist", "album", "album_artist"];
    const values = cibles.flatMap((r) => fields.map((f) => [`${rows.indexOf(r)}:${f}`, r.values[f]]));
    const { result, error } = await sendJson<[string, string][]>("/api/tags/clean", "POST", { values, rules });
    if (error || !result?.data) return say(error ?? $t("msg.nettoyage_impossible"), false, true);
    const avant = snapshot();
    let n = 0;
    for (const [key, value] of result.data) {
      const [i, f] = key.split(":");
      const row = rows[Number(i)];
      if (row && row.values[f as TagField] !== value) {
        row.values[f as TagField] = value;
        n++;
      }
    }
    if (n > 0) {
      remember(avant);
      say($t("workshop.cleaned", { n }), true);
    } else say($t("clean.nothing"));
  }

  /** Artiste de l'album vide : l'artiste le plus fréquent, sans ses invités. */
  function fillAlbumArtist() {
    const counts = new Map<string, number>();
    for (const r of editable) {
      const main = r.values.artist.replace(/\s+(feat\.?|ft\.?|featuring)\s.+$/i, "").trim();
      if (main) counts.set(main, (counts.get(main) ?? 0) + 1);
    }
    const best = [...counts.entries()].sort((a, b) => b[1] - a[1])[0]?.[0];
    if (!best) return;
    const targets = editable.filter((r) => empty(r, "album_artist"));
    remember();
    targets.forEach((r) => (r.values.album_artist = best));
    say($t("workshop.album_artist_filled", { v: best, n: tracksLabel(targets.length) }), true);
  }

  function runIssue(action: string) {
    if (action === "online") panel = "match";
    else if (action === "clean") clean();
    else if (action === "from_path") fillFromPath();
    else fillAlbumArtist();
  }

  // Les valeurs proposées par la source, ligne par ligne
  function applyMatch(updates: { index: number; values: Partial<Record<TagField, string>> }[]) {
    remember();
    let v = 0;
    for (const { index, values } of updates) {
      Object.assign(rows[index].values, values);
      v += Object.keys(values).length;
    }
    panel = null;
    if (v > 0) say($t("workshop.completed", { v, n: filesLabel(updates.length) }), true);
  }

  function editAll() {
    popinStore.open($t("tags.edit"), TagEditor, { paths: scope.map((r) => r.path), onsaved: () => invalidateAll() }, { size: "xl", icon: "lucide:tags" });
  }

  /** Chaque fichier porte ses modifications ; le lot est suivi jusqu'à son bilan. */
  async function write() {
    if (pending.length === 0 || saving || !isAdmin) return;
    saving = true;
    const items = pending.map((r) => ({
      path: r.path,
      edit: Object.fromEntries(FIELDS.filter((f) => r.values[f].trim() !== r.original[f].trim()).map((f) => [f, r.values[f].trim()])),
    }));
    const report = await runBatch("/api/tags/each", { items }, (p) => (progress = `${p.done} / ${p.total}`));
    saving = false;
    progress = null;
    if (!report) return say($t("msg.ecriture_impossible"), false, true);
    const failed = new Set(report.failures.map((f) => f.path));
    for (const r of rows) if (!failed.has(r.path)) r.original = { ...r.values };
    if (failed.size) say($t("msg.p0_fichier_s_non_modifie_s_p1", { p0: failed.size, p1: report.failures[0].error }), false, true);
    await invalidateAll();
  }

  function revertAll() {
    remember();
    for (const r of rows) r.values = { ...r.original };
    say($t("workshop.all_reverted"), true);
  }

  // ─── Sélection des lignes (portée des outils) ───
  function toggleRow(path: string) {
    const next = new Set(selected);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selected = next;
  }
  const allChecked = $derived(editable.length > 0 && editable.every((r) => selected.has(r.path)));
  function toggleAll() {
    selected = allChecked ? new Set() : new Set(editable.map((r) => r.path));
  }

  // ─── Entrées et sortie ───
  /** Une catégorie de l'inventaire versée dans l'atelier (sans origine où revenir). */
  async function loadFromAudit(group: AuditGroup, label: string) {
    tagWorkshop.set({ paths: group.paths, label, from: null });
    await invalidate("app:workshop");
  }

  // Sortie protégée : des corrections non écrites ne partent pas sans le dire.
  let confirmingLeave = $state(false);
  let sortieAccordee = false;
  beforeNavigate((navigation) => {
    if (pending.length === 0 || sortieAccordee) return;
    navigation.cancel();
    confirmingLeave = true;
  });

  const backHref = $derived(data.from);
  function leave() {
    if (pending.length > 0 && !confirmingLeave) {
      confirmingLeave = true;
      return;
    }
    sortieAccordee = true;
    tagWorkshop.set(null);
    if (backHref) goto(backHref);
    else history.back();
  }

  // ─── Raccourcis : Ctrl+S écrit, Ctrl+Z annule ───
  function keys(e: KeyboardEvent) {
    if ($popinStore.isOpen || rows.length === 0) return;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && key === "s") {
      e.preventDefault();
      // La saisie en cours ne compte qu'à la sortie du champ : on l'y force avant d'écrire.
      (document.activeElement as HTMLElement | null)?.blur();
      tick().then(write);
      return;
    }
    if ((e.target as HTMLElement).closest("input, textarea, select")) return;
    if (mod && key === "z") {
      e.preventDefault();
      undo();
    }
  }

  const outil = "h-9 px-2.5 rounded-[9px] flex items-center gap-2 text-[13.5px] font-semibold whitespace-nowrap cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-carte) hover:text-(--rg-tx) disabled:opacity-40 disabled:cursor-default disabled:hover:bg-transparent";
  const carre = "relative w-10 h-10 shrink-0 rounded-[10px] flex items-center justify-center cursor-pointer transition-colors border border-(--rg-bd) bg-(--rg-carte) text-(--rg-tx2) hover:text-(--rg-tx) hover:border-(--rg-bd2) disabled:opacity-40 disabled:cursor-default";
</script>

<svelte:window onkeydown={keys} />

{#snippet menuButton(label: string, icon: string, open: boolean, toggle: () => void)}
  <button type="button" class="{outil} {open ? 'bg-(--rg-carte) text-(--rg-tx)' : ''}" onclick={toggle} aria-expanded={open} aria-haspopup="menu">
    <Icon {icon} width="19" class="text-(--rg-mu)" />{label}
    <Icon icon="material-symbols:expand-more-rounded" width="18" class="-ml-1 text-(--rg-mu) transition-transform {open ? 'rotate-180' : ''}" />
  </button>
{/snippet}

<!-- `overflow-clip` : un focus ou un défilement ne peut plus décaler la page entière. -->
<div class="@container flex flex-col h-full min-h-0 min-w-0 overflow-clip bg-(--rg-champ) text-(--rg-tx)">
  {#if rows.length === 0}
    <!-- Sans fichiers : l'inventaire dit ce qui cloche, un clic verse les morceaux ici. -->
    <TagAuditView {libraryId} onpick={loadFromAudit} />
  {:else}
    <!-- ─────────── En-tête ─────────── -->
    <header class="shrink-0 flex flex-wrap items-center gap-3 px-5 py-3">
      <button type="button" onclick={leave} title={$t("workshop.back")} aria-label={$t("workshop.back")}
              class="w-9 h-9 shrink-0 rounded-[10px] flex items-center justify-center cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-carte) hover:text-(--rg-tx)">
        <Icon icon="material-symbols:arrow-back-rounded" width="22" />
      </button>
      <span class="relative w-11 h-11 shrink-0 rounded-[9px] overflow-hidden bg-(--rg-s2) shadow-[0_4px_12px_rgba(0,0,0,0.35)]">
        {#if headCover}
          <img src={headCover} alt="" class="w-full h-full object-cover" />
        {:else}
          <Icon icon="material-symbols:hide-image-outline-rounded" width="22" class="absolute inset-0 m-auto text-(--rg-mu2)" />
        {/if}
      </span>
      <div class="flex-1 min-w-40">
        <p class="text-[11px] font-bold uppercase tracking-widest text-(--rg-mu)">{$t("workshop.title")}</p>
        <h1 class="text-[18px] leading-tight font-extrabold tracking-[-0.01em] truncate">{titre}</h1>
        <p class="mt-0.5 flex gap-x-2 text-[12.5px] text-(--rg-mu) truncate">
          {#if shared("album_artist") ?? shared("artist")}<b class="font-semibold text-(--rg-tx2) truncate">{shared("album_artist") ?? shared("artist")}</b><span>·</span>{/if}
          {#if shared("year")}<span>{shared("year")}</span><span>·</span>{/if}
          <span class="whitespace-nowrap">{filesLabel(rows.length)} {formats}</span>
        </p>
      </div>
      <div class="shrink-0 flex items-center gap-2">
        {#if progress}<span class="font-mono text-xs tabular-nums text-(--rg-mu)">{progress}</span>{/if}
        {#if changes > 0}
          <div class="h-10 flex items-center gap-2 pl-3 pr-1 rounded-[10px] border border-(--rg-gbd) bg-(--rg-gbg) text-[13px] whitespace-nowrap text-(--rg-tx2)">
            <span class="w-2 h-2 rounded-full bg-(--rg-g) shadow-[0_0_0_4px_color-mix(in_oklch,var(--rg-g)_15%,transparent)]"></span>
            <b class="text-(--rg-tx)">{plural(changes, "workshop.change_one", "workshop.change_many")}</b>
            <button type="button" onclick={revertAll}
                    class="h-8 px-2.5 rounded-[7px] text-[13px] font-semibold cursor-pointer transition-colors text-(--rg-tx2) hover:bg-black/10 dark:hover:bg-white/6 hover:text-(--rg-tx)">
              {$t("workshop.revert_all")}
            </button>
          </div>
        {/if}
        <button type="button" class={carre} onclick={undo} disabled={undoStack.length === 0} title={$t("workshop.undo_shortcut")} aria-label={$t("workshop.undo")}>
          <Icon icon="material-symbols:undo-rounded" width="20" />
          {#if undoStack.length > 0}
            <span class="absolute -top-1.25 -right-1.25 min-w-4.5 h-4.5 px-1.25 rounded-full border border-(--rg-bd2) bg-(--rg-s2) text-[10.5px] font-bold flex items-center justify-center text-(--rg-tx2)">{undoStack.length}</span>
          {/if}
        </button>
        {#if isAdmin}
          <button type="button" onclick={write} disabled={pending.length === 0 || saving} title={$t("workshop.write_shortcut")}
                  class="h-10 px-4 pl-3 rounded-[10px] flex items-center gap-2 text-[14px] font-extrabold whitespace-nowrap cursor-pointer transition
                         bg-(--rg-g) text-(--rg-on-g) hover:brightness-110
                         disabled:bg-(--rg-carte) disabled:text-(--rg-mu2) disabled:border disabled:border-(--rg-bd) disabled:cursor-default disabled:hover:brightness-100">
            <Icon icon={saving ? "material-symbols:progress-activity" : "material-symbols:check-rounded"} width="20" class={saving ? "animate-spin" : ""} />
            {pending.length > 0 ? `${$t("workshop.write")} ${filesLabel(pending.length)}` : $t("workshop.write")}
          </button>
        {/if}
      </div>
    </header>

    {#if !isAdmin}
      <p class="mx-5 mb-3 flex items-center gap-2 px-3.5 py-2.5 rounded-xl border border-(--rg-bd) bg-(--rg-carte) text-[13px] text-(--rg-mu)">
        <Icon icon="material-symbols:lock-outline" width="17" class="shrink-0" />{$t("server.lib_tags_admin_only")}
      </p>
    {/if}

    {#if confirmingLeave}
      <div class="mx-5 mb-3 flex items-center gap-3 px-3.5 py-2.5 rounded-xl border border-(--rg-ambd) bg-(--rg-ambg) text-[13.5px]">
        <Icon icon="material-symbols:warning-outline-rounded" width="19" class="shrink-0 text-(--rg-am)" />
        <span class="flex-1 min-w-0 text-(--rg-amtx)">{pending.length} {$tc(pending.length, "workshop.pending_file", "workshop.pending_files", {}, true)}</span>
        <button type="button" onclick={leave} class="h-8 px-3 rounded-lg font-semibold cursor-pointer text-(--rg-am) hover:bg-black/10 dark:hover:bg-white/6">{$t("tags.discard")}</button>
        <button type="button" onclick={() => (confirmingLeave = false)} class="h-8 px-3 rounded-lg font-bold cursor-pointer bg-(--rg-am) text-black">{$t("tags.keep_editing")}</button>
      </div>
    {/if}

    <!-- ─────────── Outils : portée, menus Tags et Fichiers, points à vérifier, colonnes ─────────── -->
    <div class="shrink-0 flex flex-wrap items-center gap-1 px-5 py-2 border-y border-(--rg-bd) bg-(--rg-carte)/40">
      <span class="mr-1.5 text-[13px] whitespace-nowrap text-(--rg-mu)">
        {#if selected.size > 0}
          {$t("workshop.scope", { n: selected.size, total: editable.length })}
        {:else}
          {$t("workshop.no_selection")}
        {/if}
      </span>
      {#if isAdmin}
        <span class="w-px h-5 mx-1 bg-(--rg-bd2)"></span>
        <div class="relative">
          {@render menuButton($t("workshop.menu_tags"), "material-symbols:sell-outline-rounded", tagsOpen, () => (tagsOpen = !tagsOpen))}
          <Menu bind:open={tagsOpen} align="left" class="w-84">
            <MenuAction icon="material-symbols:cloud-download-outline-rounded" title={$t("workshop.complete_online")} description={$t("workshop.desc_online")}
                        onclick={() => { tagsOpen = false; panel = panel === "match" ? null : "match"; }} />
            <MenuAction icon="material-symbols:auto-awesome-outline-rounded" title={$t("workshop.from_path")} description={$t("workshop.desc_from_path")}
                        onclick={() => { tagsOpen = false; fillFromPath(); }} />
            <MenuAction icon="material-symbols:auto-fix-normal-outline-rounded" title={$t("clean.short")} description={$t("workshop.desc_clean")}
                        onclick={() => { tagsOpen = false; clean(); }} />
            <!-- Les règles du nettoyage, à cocher avant de le lancer. -->
            <div class="flex flex-wrap gap-1 px-2 pb-2 pl-13">
              {#each RULES as rule (rule.id)}
                <label class="flex items-center gap-1.5 h-7 px-2 rounded-md text-[12px] cursor-pointer text-(--rg-tx2) hover:bg-(--rg-s2)">
                  <input type="checkbox" value={rule.id} bind:group={rules} class="checkbox-app" />{rule.label}
                </label>
              {/each}
            </div>
            <MenuAction icon="material-symbols:format-list-numbered-rounded" title={$t("tags.number_tracks")} description={$t("workshop.desc_number")}
                        onclick={() => { tagsOpen = false; number(); }} />
            <MenuAction icon="material-symbols:edit-note-outline-rounded" title={$t("ui.tout_modifier")} description={$t("workshop.desc_cover")}
                        onclick={() => { tagsOpen = false; editAll(); }} />
          </Menu>
        </div>
        <div class="relative">
          {@render menuButton($t("workshop.menu_files"), "material-symbols:folder-open-outline-rounded", filesOpen, () => (filesOpen = !filesOpen))}
          <Menu bind:open={filesOpen} align="left" class="w-84">
            <MenuAction icon="material-symbols:drive-file-rename-outline-outline-rounded" title={$t("workshop.rename_files")} description={$t("workshop.desc_rename")}
                        onclick={() => { filesOpen = false; panel = panel === "rename" ? null : "rename"; }} />
            <MenuAction icon="material-symbols:history-rounded" title={$t("history.title")} description={$t("workshop.desc_history")}
                        onclick={() => { filesOpen = false; panel = panel === "journal" ? null : "journal"; }} />
          </Menu>
        </div>
      {/if}
      <span class="flex-1"></span>

      <!-- Points à vérifier : la pastille ouvre leur liste, chacun avec sa correction. -->
      <div class="relative">
        <button type="button" onclick={() => (issuesOpen = !issuesOpen)} aria-expanded={issuesOpen}
                class="h-8.5 pl-2.5 pr-3 rounded-full border flex items-center gap-1.5 text-[13px] font-semibold whitespace-nowrap cursor-pointer transition-colors
                       {issues.length === 0
                         ? 'border-(--rg-bd) text-(--rg-gtx) hover:border-(--rg-bd2)'
                         : onlyIssues || issuesOpen
                           ? 'bg-(--rg-ambg) border-(--rg-ambd) text-(--rg-am)'
                           : 'border-(--rg-ambd) text-(--rg-am) hover:bg-(--rg-ambg)'}">
          <Icon icon={issues.length === 0 ? "material-symbols:done-all-rounded" : "material-symbols:warning-outline-rounded"} width="17" />
          {issues.length === 0 ? $t("workshop.consistent") : plural(issues.length, "workshop.issue_one", "workshop.issue_many")}
          {#if onlyIssues}<Icon icon="material-symbols:filter-alt" width="15" />{/if}
        </button>
        <Menu bind:open={issuesOpen} class="w-90">
          {#if issues.length === 0}
            <p class="px-2 py-2.5 text-[13px] text-(--rg-mu)">{changes > 0 ? $t("workshop.remember_write") : $t("workshop.no_issue")}</p>
          {:else}
            {#each issues as issue (issue.key)}
              <div class="flex items-center gap-2 px-2 py-2 rounded-lg text-[13.5px] text-(--rg-tx2)">
                <span class="flex-1 min-w-0">{$t(`workshop.issue_${issue.key}`)}</span>
                <b class="font-bold tabular-nums text-(--rg-tx)">{issue.n}</b>
                {#if isAdmin}
                  <button type="button" onclick={() => { issuesOpen = false; runIssue(issue.action); }}
                          class="h-7 px-2.5 rounded-md flex items-center gap-1 text-[12.5px] font-bold cursor-pointer text-(--rg-gtx) hover:bg-(--rg-gbg)">
                    <Icon icon={issue.action === "online" ? "material-symbols:cloud-download-outline-rounded" : issue.action === "from_path" ? "material-symbols:auto-awesome-outline-rounded" : "material-symbols:auto-fix-normal-outline-rounded"} width="15" />
                    {$t(`workshop.fix_${issue.action}`)}
                  </button>
                {/if}
              </div>
            {/each}
            <hr class="my-1.5 border-(--rg-bd)" />
            <button type="button" onclick={() => (onlyIssues = !onlyIssues)}
                    class="w-full flex items-center gap-2.5 px-2 py-2 rounded-lg text-[13.5px] text-left cursor-pointer hover:bg-(--rg-s2)">
              <span class="w-4.5 h-4.5 rounded-[5px] border-2 flex items-center justify-center {onlyIssues ? 'bg-(--rg-g) border-(--rg-g) text-(--rg-on-g)' : 'border-(--rg-bd2) text-transparent'}">
                <Icon icon="material-symbols:check-rounded" width="14" />
              </span>
              {$t("workshop.show_only_issues", { n: tracksLabel(issueCount) })}
            </button>
          {/if}
        </Menu>
      </div>

      <div class="relative">
        <button type="button" class="{outil} {columnsOpen ? 'bg-(--rg-carte) text-(--rg-tx)' : ''}" onclick={() => (columnsOpen = !columnsOpen)}
                aria-expanded={columnsOpen} title={$t("workshop.columns")} aria-label={$t("workshop.columns")}>
          <Icon icon="material-symbols:view-column-outline-rounded" width="19" class="text-(--rg-mu)" /><span class="@max-5xl:hidden">{$t("workshop.columns")}</span>
        </button>
        <Menu bind:open={columnsOpen} class="w-58">
          <p class="px-2.5 pt-2 pb-1.5 text-[11px] font-bold tracking-widest uppercase text-(--rg-mu)">{$t("workshop.shown_columns")}</p>
          {#each ALL_COLUMNS as column (column)}
            {@const on = column === "title" || shown.includes(column)}
            <button type="button" disabled={column === "title"}
                    onclick={() => (shown = on ? shown.filter((c) => c !== column) : [...shown, column])}
                    class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-lg text-[13px] text-left cursor-pointer transition-colors hover:bg-(--rg-s2) disabled:opacity-40 disabled:cursor-default">
              <span class="w-4.5 h-4.5 rounded-[5px] border-2 flex items-center justify-center {on ? 'bg-(--rg-g) border-(--rg-g) text-(--rg-on-g)' : 'border-(--rg-bd2) text-transparent'}">
                <Icon icon="material-symbols:check-rounded" width="14" />
              </span>
              {columnLabel(column)}
            </button>
          {/each}
        </Menu>
      </div>
    </div>

    <!-- ─────────── Panneau d'outil ouvert (source en ligne, renommage, journal) ─────────── -->
    {#if panel}
      <div class="shrink-0 max-h-[45%] overflow-y-auto scrollbar-app px-5 py-4 border-b border-(--rg-bd) bg-(--rg-carte)" transition:slide={{ duration: 180 }}>
        <div class="flex justify-end -mt-1 mb-1">
          <button type="button" class="w-8 h-8 rounded-lg flex items-center justify-center cursor-pointer text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx)"
                  onclick={() => (panel = null)} aria-label={$t("common.close")} title={$t("common.close")}>
            <Icon icon="material-symbols:close-rounded" width="18" />
          </button>
        </div>
        {#if panel === "match"}
          <MetadataMatch query={`${data.album?.artist ?? shared("album_artist") ?? shared("artist") ?? ""} ${data.album?.title ?? shared("album") ?? ""}`.trim()}
                         tracks={rows.map((r, i) => ({ index: i, title: r.values.title, track_number: Number(r.values.track_number) || null, duration: Math.round(data.rows.find((tr) => tr.path === r.path)?.duration ?? 0) || null }))}
                         onapply={applyMatch} />
        {:else if panel === "rename"}
          <RenamePanel {libraryId} files={rows.map((r) => ({ path: r.path, tags: r.original }))} dirty={pending.length > 0} ondone={() => invalidateAll()} />
        {:else if panel === "journal"}
          <BatchJournal ondone={() => invalidateAll()} />
        {/if}
      </div>
    {/if}

    <!-- ─────────── Tableau ─────────── -->
    <div class="flex-1 min-h-0 overflow-auto scrollbar-app">
      <table class="w-full border-separate border-spacing-0 text-[13px]">
        <thead class="sticky top-0 z-10">
          <tr class="text-left text-[11px] font-bold uppercase tracking-[0.08em] text-(--rg-mu2)">
            <th class="sticky left-0 z-1 w-12 h-9.5 pl-5 pr-2 border-b border-(--rg-bd) bg-(--rg-champ)">
              {#if isAdmin}
                <input type="checkbox" class="checkbox-app" checked={allChecked} onchange={toggleAll} aria-label={$t("workshop.select_all")} />
              {/if}
            </th>
            <th class="w-12 border-b border-(--rg-bd) bg-(--rg-champ)"></th>
            {#each columns as col (col)}
              <th class="px-2 border-b border-(--rg-bd) bg-(--rg-champ) whitespace-nowrap {NARROW.has(col) ? 'w-16' : col === 'file' ? 'min-w-56' : 'min-w-40'}">
                <span class="flex items-center gap-1 group/th">
                  {columnLabel(col)}
                  {#if col !== "title"}
                    <button type="button" class="opacity-0 group-hover/th:opacity-100 cursor-pointer text-(--rg-mu2) hover:text-(--rg-tx)"
                            onclick={() => (shown = shown.filter((c) => c !== col))} title={$t("workshop.hide_column")} aria-label={$t("workshop.hide_column")}>
                      <Icon icon="material-symbols:close-rounded" width="13" />
                    </button>
                  {/if}
                </span>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each shownRows as row (row.path)}
            {@const coche = selected.has(row.path)}
            {@const modifie = dirty(row)}
            <tr class="group {coche ? 'bg-(--rg-creux-on)' : 'hover:bg-(--rg-carte)'} {row.readable && row.writable ? '' : 'opacity-55'}"
                title={!row.readable ? $t("workshop.incomplete") : row.writable ? row.path : $t(isCueTrack(row.path) ? "msg.tags_piste_cue" : "msg.format_non_reinscriptible")}>
              <td class="sticky left-0 pl-5 pr-2 h-11 border-b border-(--rg-line) {coche ? 'bg-(--rg-creux-on)' : 'bg-(--rg-champ) group-hover:bg-(--rg-carte)'}">
                <span class="flex items-center gap-1.5">
                  {#if isAdmin}
                    <input type="checkbox" class="checkbox-app" checked={coche} disabled={!row.writable || !row.readable} onchange={() => toggleRow(row.path)} />
                  {/if}
                  {#if modifie}<span class="w-1.5 h-1.5 rounded-full bg-(--rg-am)" title={$t("workshop.modified")}></span>{/if}
                </span>
              </td>
              <td class="px-1 border-b border-(--rg-line)">
                {#if row.cover}<img src={row.cover} alt="" class="w-8 h-8 rounded-md object-cover shadow-[0_2px_6px_rgba(0,0,0,0.25)]" />{:else}<div class="w-8 h-8 rounded-md bg-(--rg-s2)"></div>{/if}
              </td>
              {#each columns as col (col)}
                <td class="px-1 border-b border-(--rg-line)">
                  {#if col === "file"}
                    <span class="block px-2 truncate max-w-80 font-mono text-[11.5px] text-(--rg-mu)" title={row.path}>{fileLabel(row.path)}</span>
                  {:else}
                    {@const change = row.values[col].trim() !== row.original[col].trim()}
                    {@const manque = (col === "title" || col === "artist" || col === "album") && row.values[col].trim() === ""}
                    {@const propose = row.writable && row.readable ? suggestion(row, col) : ""}
                    <!-- Cellule vide : le chemin propose une valeur, Entrée l'accepte. -->
                    <input bind:value={row.values[col]} disabled={!row.writable || !row.readable} onfocus={focusCell} onblur={blurCell}
                           onkeydown={(e) => { if (e.key === "Enter" && propose) { e.preventDefault(); row.values[col] = propose; } }}
                           placeholder={propose || (manque ? $t("workshop.missing") : "")}
                           title={propose ? $t("workshop.suggestion_hint") : change ? `${$t("workshop.before")} : ${row.original[col] || $t("workshop.was_empty")}` : undefined}
                           class="w-full h-8 px-2 rounded-md border border-transparent bg-transparent outline-none transition-colors
                                  focus:bg-(--rg-carte) focus:border-(--rg-gbd) focus:ring-0
                                  {propose ? 'placeholder:italic placeholder:text-(--rg-gtx)/60' : 'placeholder:text-red-500/70 dark:placeholder:text-red-400/70'}
                                  {NARROW.has(col) ? 'tabular-nums text-center' : ''}
                                  {change ? 'text-(--rg-am) font-semibold' : 'text-(--rg-tx)'}" />
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  {#if notice}
    <div class="fixed left-1/2 bottom-30 -translate-x-1/2 z-50 flex items-center gap-2.5 py-2.75 pl-3 pr-4 rounded-xl text-[13.5px] font-semibold whitespace-nowrap
                bg-(--rg-carte) border border-(--rg-bd2) shadow-[0_18px_40px_rgb(0_0_0/0.45)]" role="status">
      <Icon icon={notice.error ? "material-symbols:error-outline-rounded" : "material-symbols:check-rounded"} width="20" class={notice.error ? "text-red-500" : "text-(--rg-g)"} />{notice.text}
      {#if notice.undoable}
        <button type="button" onclick={undo} class="ml-2 font-bold cursor-pointer text-(--rg-gtx)">{$t("workshop.undo")}</button>
      {/if}
    </div>
  {/if}
</div>
