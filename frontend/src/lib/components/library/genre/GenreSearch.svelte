<script lang="ts">
  // Recherche de la page Genres : au fil de la frappe, la liste des genres qui correspondent
  // (pochettes, poids) ; un clic en coche un, la liste reste ouverte pour en prendre d'autres.
  // Les genres cochés deviennent des pastilles dans le champ. Entrée sans ligne choisie :
  // filtre sur le texte, comme avant.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import { highlight, searchGenres } from "$lib/utils/genreFilter";
  import type { GenreView } from "$lib/types/response/library";

  let {
    genres,
    query = $bindable(""),
    picked = $bindable<string[]>([]),
    placeholder,
    class: classes = "",
  }: {
    genres: GenreView[];
    query?: string;
    /** Noms des genres cochés. */
    picked?: string[];
    placeholder: string;
    class?: string;
  } = $props();

  let open = $state(false);
  let active = $state(-1);
  let root = $state<HTMLDivElement | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);

  const results = $derived(searchGenres(genres, query).slice(0, 60));
  const pickedSet = $derived(new Set(picked));

  $effect(() => {
    void query;
    active = -1;
  });

  function toggle(name: string) {
    picked = pickedSet.has(name) ? picked.filter((n) => n !== name) : [...picked, name];
    input?.focus();
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      open = true;
      const n = results.length;
      if (!n) return;
      active = e.key === "ArrowDown" ? (active + 1) % n : (active <= 0 ? n - 1 : active - 1);
      listEl?.querySelector(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (open && active >= 0 && results[active]) toggle(results[active].name);
      else open = false;
    } else if (e.key === "Escape") {
      if (open) {
        e.stopPropagation();
        open = false;
      } else if (query) {
        query = "";
      }
    } else if (e.key === "Backspace" && !query && picked.length) {
      picked = picked.slice(0, -1);
    }
  }

  // Un clic ailleurs referme la liste.
  function onWindowPointer(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }

  const plural = (n: number, one: string, many: string) => `${formatNumber(n)} ${$t(n === 1 ? one : many)}`;
  const k = "font-mono text-[10.5px] font-semibold px-1.5 py-px rounded-[5px] border border-(--rg-bd) text-(--rg-tx2) mr-1";
</script>

<svelte:window onpointerdown={onWindowPointer} />

<div bind:this={root} class="relative {classes}">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="rg-field min-h-9.5 flex flex-wrap items-center gap-1.5 py-1 pl-3 pr-2 rounded-[10px] border bg-(--rg-carte) cursor-text transition-shadow
              {open ? 'border-(--rg-gbd) ring-4 ring-(--rg-gbg)' : 'border-(--rg-bd) hover:border-(--rg-bd2)'}"
       onclick={() => input?.focus()}>
    <Icon icon="material-symbols:search-rounded" width="18" class="shrink-0 {open ? 'text-(--rg-gtx)' : 'text-(--rg-mu)'}" />
    {#each picked as name (name)}
      <span class="h-6.5 inline-flex items-center gap-1 pl-2.5 pr-1 rounded-full text-[12.5px] font-semibold whitespace-nowrap
                   bg-(--rg-gbg) border border-(--rg-gbd) text-(--rg-gtx)">
        {name}
        <button type="button" class="w-4.5 h-4.5 rounded-full flex items-center justify-center cursor-pointer bg-black/15 hover:bg-black/30"
                aria-label={$t("genres_view.remove", { name })} title={$t("genres_view.remove", { name })} onclick={(e) => { e.stopPropagation(); toggle(name); }}>
          <Icon icon="material-symbols:close-rounded" width="12" />
        </button>
      </span>
    {/each}
    <input bind:this={input} bind:value={query} role="combobox" aria-expanded={open} aria-controls="genre-search-list" aria-autocomplete="list"
           class="flex-1 min-w-24 h-7 p-0 bg-transparent border-0 outline-0 focus:ring-0 text-sm text-(--rg-tx) placeholder:text-(--rg-ph)"
           placeholder={picked.length ? "" : placeholder} onfocus={() => (open = true)} oninput={() => (open = true)} onkeydown={onKeydown} />
    {#if query || picked.length}
      <button type="button" class="shrink-0 text-(--rg-mu) hover:text-(--rg-tx) cursor-pointer" aria-label={$t("genres_view.clear_filters")} title={$t("genres_view.clear_filters")}
              onclick={(e) => { e.stopPropagation(); query = ""; picked = []; }}>
        <Icon icon="material-symbols:close-rounded" width="16" />
      </button>
    {/if}
  </div>

  {#if open}
    <div id="genre-search-list" role="listbox" aria-multiselectable="true"
         class="absolute z-40 top-full mt-2 left-0 w-110 max-w-[calc(100vw-2rem)] rounded-2xl overflow-hidden border border-(--rg-bd) bg-(--rg-carte)
                shadow-[0_30px_70px_-20px_rgba(0,0,0,0.55)]">
      <div class="flex items-center justify-between px-4 pt-3 pb-2 text-[11.5px] font-semibold text-(--rg-mu2)">
        <span>{query.trim()
          ? $t(results.length === 1 ? "genres_view.search_match_one" : "genres_view.search_match", { n: formatNumber(results.length), q: query.trim() })
          : plural(genres.length, "library_head.genres_one", "library_head.genres_n")}</span>
        {#if picked.length}<span>{$t(picked.length === 1 ? "genres_view.picked_one" : "genres_view.picked_n", { n: picked.length })}</span>{/if}
      </div>
      <div bind:this={listEl} class="max-h-[min(400px,55vh)] overflow-y-auto scrollbar-app pb-1.5">
        {#each results as g, i (g.name)}
          {@const on = pickedSet.has(g.name)}
          <button type="button" role="option" aria-selected={on} data-i={i}
                  class="w-[calc(100%-12px)] mx-1.5 flex items-center gap-3 px-3 py-2 rounded-xl text-left cursor-pointer transition-colors
                         {i === active ? 'bg-(--rg-s2)' : 'hover:bg-(--rg-s2)'}"
                  onmouseenter={() => (active = i)} onclick={() => toggle(g.name)}>
            <span class="w-10 h-10 shrink-0 rounded-[9px] overflow-hidden grid grid-cols-2 bg-(--rg-s2) shadow-[0_2px_6px_rgba(0,0,0,0.25)]">
              {#each [0, 1, 2, 3] as c (c)}
                {#if g.covers[c]}<CoverImg path={g.covers[c]} alt="" class="w-full h-full" />{:else}<span class="bg-(--rg-s2)"></span>{/if}
              {/each}
            </span>
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm font-semibold text-(--rg-tx)">
                {#each highlight(g.name, query) as part, j (j)}{#if part.hit}<mark class="bg-(--rg-gbg) text-inherit rounded-[3px] px-px">{part.text}</mark>{:else}{part.text}{/if}{/each}
              </span>
              <span class="block truncate text-xs text-(--rg-mu)">
                {plural(g.total_tracks, "library_head.tracks_one", "library_head.tracks_n")} · {plural(g.total_albums, "library_head.albums_one", "library_head.albums_n")}
              </span>
            </span>
            <span class="w-5 h-5 shrink-0 rounded-md flex items-center justify-center border-[1.5px]
                         {on ? 'bg-(--rg-g) border-(--rg-g) text-(--rg-on-g)' : 'border-(--rg-bd2)'}">
              {#if on}<Icon icon="material-symbols:check-rounded" width="15" />{/if}
            </span>
          </button>
        {:else}
          <p class="px-4 py-6 text-sm text-center text-(--rg-mu)">{$t("genres_view.no_match")}</p>
        {/each}
      </div>
      <div class="flex items-center gap-3.5 px-4 py-2.5 border-t border-(--rg-bd) bg-(--rg-creux) text-xs text-(--rg-mu)">
        <span class="max-sm:hidden"><span class={k}>↑↓</span>{$t("genres_view.key_choose")}</span>
        <span class="max-sm:hidden"><span class={k}>{$t("genres_view.key_enter")}</span>{$t("genres_view.key_toggle")}</span>
        <span class="max-sm:hidden"><span class={k}>{$t("genres_view.key_esc")}</span>{$t("genres_view.key_close")}</span>
        {#if picked.length}
          <button type="button" class="ml-auto font-bold text-(--rg-gtx) cursor-pointer hover:underline" onclick={() => (open = false)}>
            {$t(picked.length === 1 ? "genres_view.see_one" : "genres_view.see_n", { n: picked.length })}
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>
