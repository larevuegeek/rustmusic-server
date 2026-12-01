<script lang="ts">
  // Portrait d'un artiste (0.4) : l'actuel en grand, une image envoyée, ou un choix parmi Deezer et
  // Wikipédia. Les portraits sont communs au serveur : routes /api/covers/artists/* (administrateurs).
  import Icon from "@iconify/svelte";
  import { fade } from "svelte/transition";
  import { t, lang } from "$lib/i18n/i18n";
  import { apiFetch } from "$lib/api/http";
  import { sendJson } from "$lib/api/json";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import ArtistAvatar from "$lib/components/ui/image/ArtistAvatar.svelte";
  import SearchField from "$lib/components/ui/input/SearchField.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";

  type Candidate = { source: "deezer" | "wikipedia"; title: string; detail: string | null; thumb: string; full: string };

  let { artistId, name, portrait = null, onchange }: {
    artistId: string;
    name: string;
    portrait?: string | null;
    /** Le portrait a changé (la page appelante se recharge). */
    onchange?: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let current = $state<string | null>(portrait);
  // svelte-ignore state_referenced_locally
  let query = $state(name);
  let results = $state<Candidate[]>([]);
  let searching = $state(false);
  let searchFailed = $state(false);
  let source = $state<"all" | "deezer" | "wikipedia">("all");
  let selected = $state<Candidate | null>(null);
  let busy = $state(false);
  let fichier = $state<HTMLInputElement | null>(null);

  const shown = $derived(source === "all" ? results : results.filter((r) => r.source === source));
  const count = (s: string) => results.filter((r) => r.source === s).length;

  const errorOf = (o: { result: { errors: Record<string, string> } | null; error: string | null }) =>
    o.error ?? Object.values(o.result?.errors ?? {})[0] ?? "";

  // Seule la dernière recherche lancée s'affiche.
  let request = 0;
  async function search() {
    const q = query.trim();
    if (!q) return;
    const n = ++request;
    searching = true;
    searchFailed = false;
    selected = null;
    const { result } = await sendJson<Candidate[]>(`/api/covers/artists/portraits?q=${encodeURIComponent(q)}&lang=${$lang}`);
    if (n !== request) return;
    searching = false;
    searchFailed = !result?.valid;
    results = result?.data ?? [];
  }
  // Dès l'ouverture : le nom de l'artiste.
  $effect(() => {
    void search();
  });

  /** La boîte de fichier native de la 0.4 devient un envoi au serveur. */
  async function upload(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    busy = true;
    const body = new FormData();
    body.append("image", file);
    const res = await apiFetch(`/api/covers/artists/${artistId}/upload`, { method: "POST", body });
    busy = false;
    const json = res.ok ? await res.json().catch(() => null) : null;
    if (!json?.valid) {
      toasts.push({ type: "error", title: $t("notify.error"), message: $t("notify.not_an_image") });
      return;
    }
    current = (json.data as string | null) ?? current;
    selected = null;
    onchange?.();
    toasts.push({ type: "success", title: name, message: $t("notify.portrait_updated") });
  }

  async function remove() {
    busy = true;
    const outcome = await sendJson(`/api/covers/artists/${artistId}`, "DELETE");
    busy = false;
    if (!outcome.result?.valid) {
      toasts.push({ type: "error", title: $t("notify.error"), message: errorOf(outcome) });
      return;
    }
    current = null;
    onchange?.();
    toasts.push({ type: "success", title: name, message: $t("notify.portrait_removed") });
  }

  async function apply() {
    if (!selected) return;
    busy = true;
    const outcome = await sendJson<string>(`/api/covers/artists/${artistId}/url`, "POST", { url: selected.full });
    busy = false;
    if (!outcome.result?.valid) {
      toasts.push({ type: "error", title: $t("notify.error"), message: errorOf(outcome) });
      return;
    }
    onchange?.();
    toasts.push({ type: "success", title: name, message: $t("notify.portrait_updated") });
    popinStore.close();
  }

  const fans = (n: string | null) => $t("portrait.fans", { n: Number(n ?? 0).toLocaleString($lang) });
  const action = "w-full h-9.5 px-3.5 inline-flex items-center justify-center gap-2 rounded-[10px] border text-[13px] font-semibold cursor-pointer transition-colors disabled:opacity-50 disabled:cursor-default";
</script>

<div class="biblio-maquette flex flex-col h-full">
<div class="grid grid-cols-[260px_minmax(0,1fr)] max-md:grid-cols-1 min-h-115 flex-1 min-h-0 overflow-y-auto scrollbar-app">
  <!-- ─── Le portrait : actuel, ou l'aperçu de celui qu'on s'apprête à prendre ─── -->
  <aside class="flex flex-col items-center gap-4 p-6 border-r max-md:border-r-0 max-md:border-b border-(--rg-bd) bg-(--rg-creux)">
    <p class="self-start text-[11px] font-bold uppercase tracking-[0.1em] {selected ? 'text-(--rg-gtx)' : 'text-(--rg-mu)'}">
      {$t(selected ? "portrait.preview" : "portrait.current")}
    </p>
    <div class="relative w-50 h-50 shrink-0 rounded-full overflow-hidden bg-(--rg-s2) shadow-[0_18px_40px_rgba(0,0,0,0.25)]
                {selected ? 'ring-3 ring-(--rg-g) ring-offset-4 ring-offset-(--rg-creux)' : ''}">
      {#key selected?.full ?? current}
        <div class="absolute inset-0" in:fade={{ duration: 180 }}>
          {#if selected}
            <img src={selected.full} alt="" class="w-full h-full object-cover" />
          {:else if current}
            <CoverImg path={current} alt={name} class="w-full h-full" />
          {:else}
            <ArtistAvatar {name} deux class="w-full h-full text-[64px] tracking-[-0.02em]" />
          {/if}
        </div>
      {/key}
    </div>
    <div class="text-center min-w-0 w-full">
      <p class="text-[15px] font-bold truncate text-(--rg-tx)">{selected?.title ?? name}</p>
      <p class="text-[12.5px] text-(--rg-mu)">
        {#if selected}{selected.source === "deezer" ? "Deezer" : "Wikipédia"}{:else if !current}{$t("portrait.none")}{/if}
      </p>
    </div>

    <div class="mt-auto w-full flex flex-col gap-2">
      <button type="button" class="{action} border-(--rg-bd2) text-(--rg-tx) hover:bg-(--rg-s2)" disabled={busy} onclick={() => fichier?.click()}>
        <Icon icon="material-symbols:upload-file-outline-rounded" width="18" />{$t("portrait.choose_file")}
      </button>
      <input bind:this={fichier} type="file" accept="image/jpeg,image/png,image/webp" class="hidden" onchange={upload} />
      {#if current && !selected}
        <button type="button" class="{action} border-transparent text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)" disabled={busy} onclick={remove}>
          <Icon icon="material-symbols:hide-image-outline-rounded" width="18" />{$t("menu.remove_portrait")}
        </button>
      {/if}
    </div>
  </aside>

  <!-- ─── Recherche en ligne ─── -->
  <section class="flex flex-col gap-4 p-6 min-w-0">
    <form class="flex items-center gap-2.5" onsubmit={(e) => { e.preventDefault(); void search(); }}>
      <SearchField bind:value={query} class="flex-1 min-w-0" placeholder={$t("portrait.search_placeholder")} clearLabel={$t("common.clear")} />
      <button type="submit" class="h-9.5 px-4 shrink-0 rounded-[10px] text-[13px] font-bold cursor-pointer bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 disabled:opacity-50"
              disabled={searching || !query.trim()}>{$t("portrait.search")}</button>
    </form>

    <SegmentedControl variant="discret" class="self-start" label={$t("portrait.sources")} value={source} onchange={(v) => (source = v as typeof source)}
                      options={[
                        { value: "all", label: `${$t("portrait.source_all")} · ${results.length}` },
                        { value: "deezer", label: `Deezer · ${count("deezer")}` },
                        { value: "wikipedia", label: `Wikipédia · ${count("wikipedia")}` },
                      ]} />

    <div class="flex-1 min-h-0 max-h-90 overflow-y-auto scrollbar-app -mx-1 px-1 pb-1">
      {#if searching}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(112px,1fr))] gap-x-3 gap-y-4">
          {#each Array(8) as _, i (i)}
            <div class="flex flex-col items-center gap-2 animate-pulse">
              <span class="w-full aspect-square rounded-full bg-(--rg-s2)"></span>
              <span class="w-3/4 h-3 rounded bg-(--rg-s2)"></span>
            </div>
          {/each}
        </div>
      {:else if shown.length === 0}
        <div class="h-full min-h-60 flex flex-col items-center justify-center gap-2 text-center text-(--rg-mu)">
          <Icon icon={searchFailed ? "material-symbols:wifi-off-rounded" : "material-symbols:image-search-rounded"} width="34" />
          <p class="text-sm">{$t(searchFailed ? "portrait.offline" : "portrait.empty")}</p>
        </div>
      {:else}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(112px,1fr))] gap-x-3 gap-y-4">
          {#each shown as c (c.full)}
            {@const on = selected?.full === c.full}
            <button type="button" onclick={() => (selected = on ? null : c)} title={c.detail ?? c.title}
                    class="group flex flex-col items-center gap-1.5 min-w-0 p-1.5 rounded-2xl cursor-pointer text-center transition-colors {on ? 'bg-(--rg-gbg)' : 'hover:bg-(--rg-s2)'}">
              <span class="relative w-full aspect-square rounded-full overflow-hidden bg-(--rg-s2) {on ? 'ring-3 ring-(--rg-g)' : ''}">
                <img src={c.thumb} alt="" loading="lazy" class="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105" />
                {#if on}
                  <span class="absolute inset-0 flex items-center justify-center bg-black/35 text-white"><Icon icon="material-symbols:check-circle-rounded" width="30" /></span>
                {/if}
              </span>
              <span class="w-full text-[12.5px] font-semibold truncate text-(--rg-tx)">{c.title}</span>
              <span class="w-full -mt-1 flex items-center justify-center gap-1 text-[11px] text-(--rg-mu) truncate">
                <Icon icon={c.source === "deezer" ? "material-symbols:group-outline-rounded" : "simple-icons:wikipedia"} width="12" class="shrink-0" />
                <span class="truncate">{c.source === "deezer" ? fans(c.detail) : (c.detail ?? "Wikipédia")}</span>
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </section>
</div>

<!-- Pied fixe : fermer, ou prendre le portrait choisi. -->
<div class="shrink-0 flex items-center justify-end gap-2.5 px-6 py-3.5 border-t border-(--rg-bd) bg-(--rg-creux)">
  <button type="button" class="h-10 px-4 rounded-xl text-sm font-semibold cursor-pointer text-(--rg-tx2) hover:bg-(--rg-s2)" onclick={() => popinStore.close()}>
    {$t("batch.close")}
  </button>
  <button type="button" class="h-10 pl-4 pr-5 rounded-xl text-sm font-bold cursor-pointer flex items-center gap-2 bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition disabled:opacity-40 disabled:cursor-default"
          onclick={apply} disabled={!selected || busy}>
    <Icon icon={busy ? "lucide:loader-2" : "material-symbols:check-rounded"} width={17} class={busy ? "animate-spin" : ""} />
    {$t("portrait.use")}
  </button>
</div>
</div>
