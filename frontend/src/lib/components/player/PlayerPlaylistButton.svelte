<script lang="ts">
  // « Ajouter à une playlist » directement dans le lecteur (#61), sans passer par le menu
  // du morceau : un petit « + » après l'année et le genre, puis les playlists classiques du profil.
  import Icon from "@iconify/svelte";
  import { tick } from "svelte";
  import { scale } from "svelte/transition";

  import { page } from "$app/state";
  import { addToPlaylist } from "#lib/actions/playlist/PlaylistAction.ts";
  import PlaylistForm from "#lib/components/playlist/PlaylistForm.svelte";
  import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
  import { t, tc } from "#lib/i18n/i18n.ts";
  import { couverturesPlaylists } from "#lib/stores/playlist/covers.store.ts";
  import { popinStore } from "#lib/stores/ui/popin/popin.store.ts";
  import type { TrackListRow } from "#lib/types/response/library.ts";
  import type { Playlist } from "#lib/types/response/playlist.ts";
  import { highlight } from "#lib/utils/genreFilter.ts";
  import { menuKeys } from "#lib/utils/menuKeys.ts";
  import { motion } from "#lib/utils/motion.ts";
  import { playlistGroups, SEARCH_FROM } from "#lib/utils/playlistPicker.ts";
  import { closeOnOutside, portal } from "#lib/utils/portal.ts";

  let { track, class: classes = "" }: { track: TrackListRow; class?: string } = $props();

  let open = $state(false);
  let query = $state("");
  /** La ligne qu'Entrée choisit ; -1 : aucune. */
  let cursor = $state(-1);
  let root: HTMLElement | null = $state(null);
  let menuEl: HTMLElement | null = $state(null);
  /** Place du menu au-dessus du « + », gardée dans la fenêtre. */
  let place = $state("");
  let listEl: HTMLElement | null = $state(null);

  // Une intelligente se remplit seule : seules les classiques reçoivent un morceau.
  const playlists = $derived(((page.data.playlists ?? []) as Playlist[]).filter((p) => !p.is_smart && !p.is_mix));
  const searchable = $derived(playlists.length >= SEARCH_FROM);
  const searching = $derived(searchable && query.trim() !== "");
  const groups = $derived(playlistGroups(playlists, query));
  const shown = $derived(groups.flatMap((g) => g.playlists));

  $effect(() => {
    if (open) return closeOnOutside(() => [root, menuEl], () => (open = false));
  });

  const WIDTH = 304;
  const MARGIN = 8;

  function position() {
    if (!root) return;
    const at = root.getBoundingClientRect();
    const left = Math.max(MARGIN, Math.min(at.left, innerWidth - WIDTH - MARGIN));
    place = `left: ${left}px; bottom: ${innerHeight - at.top + MARGIN}px; max-height: ${at.top - 2 * MARGIN}px`;
  }

  function toggle() {
    query = "";
    cursor = -1;
    position();
    open = !open;
  }

  async function add(pl: Playlist, chosen = track) {
    open = false;
    await addToPlaylist(pl, [chosen]);
  }

  function create() {
    open = false;
    // Le temps de nommer la playlist, le lecteur a pu passer au suivant
    const chosen = track;
    popinStore.open($t("playlist.new"), PlaylistForm, { oncreated: (pl: Playlist) => add(pl, chosen) }, { icon: "lucide:list-music" });
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      const chosen = shown[cursor];
      if (chosen) void add(chosen);
    } else if (e.key === "ArrowDown" && shown.length) cursor = Math.min(cursor + 1, shown.length - 1);
    else if (e.key === "ArrowUp" && cursor > 0) cursor -= 1;
    else return;
    e.preventDefault();
    requestAnimationFrame(() => listEl?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" }));
  }

  // Une fois le menu sorti du lecteur : le déplacer ferait perdre le curseur au champ.
  const focus = (el: HTMLInputElement) => void tick().then(() => el.focus());
</script>

<svelte:window onresize={() => open && position()} />

<div class="flex shrink-0 {classes}" bind:this={root}>
  <button type="button" class="group shrink-0 w-6 h-6 -my-1 flex items-center justify-center cursor-pointer"
          title={$t("menu.add_to_playlist")} aria-label={$t("menu.add_to_playlist")} aria-haspopup="dialog" aria-expanded={open} onclick={toggle}>
    <span class="w-4 h-4 rounded-full flex items-center justify-center transition-colors ring-1 ring-(--lc-trait) text-(--lc-mu)
                 group-hover:bg-(--lc-survol) group-hover:text-(--lc-tx)">
      <Icon icon="material-symbols:add-rounded" width="11" />
    </span>
  </button>

  {#if open}
    <!-- Hors du lecteur : les barres collantes des pages passeraient par-dessus. `lecteur` : ses couleurs. -->
    <div role="dialog" aria-label={$t("menu.add_to_playlist")} use:portal use:menuKeys bind:this={menuEl} style={place} transition:scale={{ duration: motion(120), start: 0.97 }}
         class="lecteur fixed z-100 flex flex-col w-76 p-1.5 rounded-[18px] border leading-normal
                bg-none! bg-(--lc-menu)! border-(--lc-menu-bd) shadow-[0_18px_40px_rgba(0,0,0,0.35)]!">
      <div class="shrink-0 flex items-center gap-3 px-2 pt-1.5 pb-2.5">
        <CoverImg path={track.thumbnail_path} class="w-10 h-10 shrink-0 rounded-[10px] ring-1 ring-black/8 dark:ring-white/8" />
        <div class="flex-1 min-w-0">
          <div class="text-[11px] font-semibold text-(--lc-mu)">{$t("menu.add_to_playlist")}</div>
          <div class="text-[14px] font-bold truncate">{track.title}</div>
        </div>
      </div>
      <div class="shrink-0 h-px mx-2 mb-1.5 bg-(--lc-menu-bd)"></div>

      {#if searchable}
        <div class="shrink-0 h-9 mx-2 mt-0.5 mb-1.5 px-2.5 flex items-center gap-2 rounded-[10px] border border-(--lc-menu-bd) bg-(--lc-survol) text-(--lc-mu)
                    transition-shadow focus-within:border-(--rg-g)/70 focus-within:ring-3 focus-within:ring-(--rg-g)/15">
          <Icon icon="material-symbols:search-rounded" width="17" class="shrink-0" />
          <input type="text" bind:value={query} use:focus maxlength="80" oninput={() => (cursor = query.trim() ? 0 : -1)} onkeydown={onSearchKey}
                 placeholder={$t("menu.playlist_search")} aria-label={$t("menu.playlist_search")}
                 class="flex-1 min-w-0 bg-transparent border-0 p-0 outline-none focus:ring-0 text-[13px] font-medium text-(--lc-tx) placeholder:text-(--lc-mu)" />
        </div>
      {/if}

      {#if !searching}
        <button type="button" onclick={create}
                class="group w-full h-11 shrink-0 flex items-center gap-3 px-2 rounded-[11px] text-left cursor-pointer transition-colors hover:bg-(--lc-survol) focus-visible:bg-(--lc-survol)">
          <span class="w-8 h-8 shrink-0 flex items-center justify-center rounded-lg bg-(--rg-g)/12 text-(--rg-gtx) transition-colors group-hover:bg-(--rg-g)/20">
            <Icon icon="material-symbols:add-rounded" width="18" />
          </span>
          <span class="flex-1 min-w-0 truncate text-[13.5px] font-semibold">{$t("playlist.new")}</span>
        </button>
      {:else if !shown.length}
        <p class="px-2 pt-2 pb-3 text-[13px] text-(--lc-mu)">{$t("menu.playlist_no_match")}</p>
      {/if}

      <div bind:this={listEl} class="flex flex-col min-h-0 max-h-96 overflow-y-auto scrollbar-app">
        {#each groups as group (group.title)}
          {#if group.title}
            <div class="shrink-0 px-2 pt-2 pb-1 text-[11px] font-semibold text-(--lc-mu)">{$t(group.title)}</div>
          {/if}
          {#each group.playlists as pl (pl.id)}
            {@const covers = $couverturesPlaylists[`playlist:${pl.id}`] ?? []}
            {@const active = shown[cursor] === pl}
            <button type="button" onclick={() => add(pl)} data-active={active || undefined}
                    class="group w-full h-11 shrink-0 flex items-center gap-3 px-2 rounded-[11px] text-left cursor-pointer transition-colors
                           hover:bg-(--lc-survol) focus-visible:bg-(--lc-survol) {active ? 'bg-(--lc-survol)' : ''}">
              <span class="relative w-8 h-8 shrink-0 rounded-lg overflow-hidden flex items-center justify-center text-white/90"
                    style="background: linear-gradient(140deg, {pl.color}, color-mix(in oklab, {pl.color} 45%, black))">
                {#if covers.length >= 4}
                  <span class="absolute inset-0 grid grid-cols-2 grid-rows-2">
                    {#each covers.slice(0, 4) as path (path)}<CoverImg {path} class="w-full h-full" />{/each}
                  </span>
                {:else if covers.length}
                  <CoverImg path={covers[0]} class="absolute inset-0 w-full h-full" />
                {:else}
                  <Icon icon={pl.icon || "lucide:list-music"} width="16" />
                {/if}
              </span>
              <span class="flex-1 min-w-0 truncate text-[13.5px] font-semibold">
                {#each searching ? highlight(pl.name, query) : [{ text: pl.name, hit: false }] as part, i (i)}<span class={part.hit ? "text-(--rg-gtx)" : ""}>{part.text}</span>{/each}
              </span>
              {#if active}
                <span class="shrink-0 px-1.75 py-0.5 rounded-md border border-(--lc-menu-bd) text-[10.5px] font-bold text-(--lc-mu)">{$t("search.key_enter")}</span>
              {:else}
                <span class="shrink-0 text-[11.5px] tabular-nums text-(--lc-mu) group-hover:hidden">
                  {pl.track_count ? $tc(pl.track_count, "home.track_one", "home.tracks_n") : $t("sidebar.empty")}
                </span>
                <Icon icon="material-symbols:add-rounded" width="18" class="shrink-0 hidden group-hover:block text-(--rg-gtx)" />
              {/if}
            </button>
          {/each}
        {/each}
      </div>
    </div>
  {/if}
</div>
