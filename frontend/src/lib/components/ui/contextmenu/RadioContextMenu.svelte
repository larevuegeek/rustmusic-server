<script lang="ts">
  // Les actions d'une station (annuaire ou favorite), au « … » ou au clic droit (0.4).
  // Pour une favorite, le serveur ajoute le nom et la place dans « Mes radios ».
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "$lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { t } from "$lib/i18n/i18n";
  import { isWebUrl } from "$lib/utils/safeHtml";
  import { playRadio } from "$lib/components/online/play";
  import { player } from "$lib/stores/player/player.store";
  import { radioStore, findFavorite } from "$lib/stores/radio/radio.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import { outputStore } from "$lib/stores/audio/output.store";
  import { sendJson } from "$lib/api/json";
  import type { RadioStation, StreamVariant } from "$lib/types/response/online";

  let { x, y, top = y, station, logoPath = null, onplay, onclose }: {
    x: number;
    y: number;
    /** Bord haut de l'ancre : le menu s'ouvre au-dessus quand la place manque en bas. */
    top?: number;
    station: RadioStation;
    /** Logo en cache, repris quand on change de flux. */
    logoPath?: string | null;
    onplay: () => void;
    onclose: () => void;
  } = $props();

  const favorite = $derived(findFavorite($radioStore.radios, station));
  const rang = $derived(favorite ? $radioStore.radios.findIndex((r) => r.id === favorite.id) : -1);

  // Qualité du flux : les versions de la station (jointes par l'annuaire, sinon demandées).
  let fetched = $state<StreamVariant[]>([]);
  const variants = $derived(station.variants?.length ? station.variants : fetched);
  $effect(() => {
    if (station.variants?.length) return;
    radioStore.variants(station.name, station.country_code).then((v) => (fetched = v)).catch(() => {});
  });
  const enCours = $derived($player.media?.kind === "radio" ? ($player.media.station ?? null) : null);
  const current = $derived(enCours?.name === station.name ? enCours.stream_url : station.stream_url);
  const label = (v: StreamVariant) => [v.codec ?? "?", v.bitrate ? `${v.bitrate} kbit/s` : null].filter(Boolean).join(" · ");

  async function chooseVariant(v: StreamVariant) {
    onclose();
    try {
      if (favorite) await radioStore.setStream(favorite.id, v);
      await playRadio({ ...station, ...v, variants: station.variants ?? [] }, favorite?.id ?? null, logoPath);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }

  function play() {
    onclose();
    onplay();
  }

  // Appareil réseau choisi : le lecteur UPnP (Sonos) lit la station, le serveur l'envoie en AirPlay.
  const lecteurReseau = $derived($outputStore.target === "network" ? $outputStore.selected : null);
  async function playOnDevice() {
    onclose();
    // Notée comme écoutée d'abord : historique, et titres annoncés retenus (AirPlay).
    await sendJson("/api/radios/play", "POST", { station, radio_id: favorite?.id ?? null });
    const { error } = await sendJson("/api/network/radio", "POST", {
      stream_url: station.stream_url, name: station.name, codec: station.codec ?? null, favicon: station.favicon ?? null,
    });
    if (error) toasts.push({ type: "error", title: $t("notify.error"), message: error });
  }

  async function toggleFavorite() {
    onclose();
    try {
      if (favorite) await radioStore.remove(favorite.id);
      else await radioStore.add(station);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }

  async function copyStream() {
    onclose();
    try {
      await navigator.clipboard.writeText(station.stream_url);
      toasts.push({ type: "success", title: $t("radios.stream_copied") });
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: String(err) });
    }
  }

  // ─── Favorite : nom et place ───
  let renommer = $state(false);
  let nom = $state("");
  function startRename() {
    nom = favorite?.name ?? station.name;
    renommer = true;
  }
  async function rename(e: SubmitEvent) {
    e.preventDefault();
    const id = favorite?.id;
    onclose();
    if (id == null || !nom.trim() || nom.trim() === favorite?.name) return;
    try {
      await radioStore.rename(id, nom);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }

  async function move(sens: -1 | 1) {
    onclose();
    const ids = $radioStore.radios.map((r) => r.id);
    const i = rang;
    const j = i + sens;
    if (i < 0 || j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    try {
      await radioStore.reorder(ids);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
      radioStore.refresh();
    }
  }

  const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
</script>

<ContextMenuShell {x} {y} {top} largeur={230} enLigne class="w-57.5" {onclose}>
    {#if renommer}
      <!-- Nouveau nom de la favorite : Entrée enregistre, Échap ferme. -->
      <form class="px-2.5 py-1.5 flex flex-col gap-2" onsubmit={rename}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nom} maxlength="128" autofocus aria-label={$t("server.radio_rename")}
               class="h-9 px-2.5 rounded-lg border text-sm outline-none bg-(--rg-champ) border-(--rg-bd) focus:border-rose-500/70 text-(--rg-tx)" />
        <div class="flex justify-end gap-1.5">
          <button type="button" onclick={() => (renommer = false)} class="h-7.5 px-2.5 rounded-lg cursor-pointer text-[13px] font-semibold text-(--rg-tx2) hover:bg-(--rg-s2)">{$t("common.cancel")}</button>
          <button type="submit" class="h-7.5 px-3 rounded-lg cursor-pointer text-[13px] font-bold bg-rose-600 text-white hover:bg-rose-500">{$t("common.save")}</button>
        </div>
      </form>
    {:else}
      <button type="button" role="menuitem" class="{ligne} hover:text-rose-600 dark:hover:text-rose-300" onclick={play}>
        <Icon icon="material-symbols:play-arrow-rounded" width="18" class="opacity-60" />
        {$t("radios.listen")}
      </button>
      {#if lecteurReseau}
        <button type="button" role="menuitem" class={ligne} onclick={playOnDevice}>
          <Icon icon="material-symbols:cast-rounded" width="17" class="opacity-60" />
          <span class="truncate">{$t("server.radio_play_on").replace("{device}", lecteurReseau.name)}</span>
        </button>
      {/if}
      <button type="button" role="menuitem" class={ligne} onclick={toggleFavorite}>
        <Icon icon={favorite ? "material-symbols:star-rounded" : "material-symbols:star-outline-rounded"} width="17"
              class={favorite ? "text-amber-500 dark:text-amber-300" : "opacity-60"} />
        {favorite ? $t("radios.unfavorite") : $t("radios.favorite")}
      </button>
      {#if favorite}
        <button type="button" role="menuitem" class={ligne} onclick={startRename}>
          <Icon icon="material-symbols:edit-outline-rounded" width="17" class="opacity-60" />
          {$t("server.radio_rename")}
        </button>
        {#if rang > 0}
          <button type="button" role="menuitem" class={ligne} onclick={() => move(-1)}>
            <Icon icon="material-symbols:arrow-back-rounded" width="17" class="opacity-60" />
            {$t("server.radio_move_earlier")}
          </button>
        {/if}
        {#if rang >= 0 && rang < $radioStore.radios.length - 1}
          <button type="button" role="menuitem" class={ligne} onclick={() => move(1)}>
            <Icon icon="material-symbols:arrow-forward-rounded" width="17" class="opacity-60" />
            {$t("server.radio_move_later")}
          </button>
        {/if}
      {/if}
      {#if variants.length > 1}
        <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
        <p class="px-3.5 pt-1.5 pb-1 text-[11px] font-bold uppercase tracking-[0.08em] text-(--rg-mu)">{$t("radios.stream_quality")}</p>
        {#each variants as v (v.stream_url)}
          {@const actif = v.stream_url === current}
          <button type="button" role="menuitemradio" aria-checked={actif} class="{ligne} {actif ? 'font-semibold' : ''}" onclick={() => chooseVariant(v)}>
            <Icon icon={actif ? "material-symbols:check-rounded" : "material-symbols:graphic-eq-rounded"} width="17"
                  class={actif ? "text-rose-600 dark:text-rose-300" : "opacity-60"} />
            <span class="flex-1 min-w-0 truncate">{label(v)}</span>
            {#if v.reduced_quality}<span class="text-[11px] text-amber-600 dark:text-amber-400">{$t("radios.reduced_short")}</span>{/if}
          </button>
        {/each}
      {/if}
      <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
      {#if isWebUrl(station.homepage)}
        <a href={station.homepage} target="_blank" rel="noopener noreferrer" role="menuitem" class={ligne} onclick={onclose}>
          <Icon icon="material-symbols:language" width="17" class="opacity-60" />
          {$t("radios.website")}
        </a>
      {/if}
      <button type="button" role="menuitem" class={ligne} onclick={copyStream}>
        <Icon icon="material-symbols:content-copy-outline-rounded" width="16" class="opacity-60" />
        {$t("radios.copy_stream")}
      </button>
    {/if}
</ContextMenuShell>
