<script lang="ts">
  // Menu d'une carte « À écouter » (0.4) : retirer l'émission de la liste, marquer l'épisode écouté, ouvrir l'émission.
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "$lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { call } from "$lib/stores/podcast/podcast.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import type { LatestEpisode } from "$lib/types/response/online";

  let { x, y, top = y, episode, onclose, onchange }: {
    x: number;
    y: number;
    /** Bord haut de l'ancre : le menu s'ouvre au-dessus quand la place manque en bas. */
    top?: number;
    episode: LatestEpisode;
    onclose: () => void;
    /** La liste a changé : à recharger. */
    onchange: () => void;
  } = $props();

  async function run(action: () => Promise<unknown>) {
    onclose();
    try {
      await action();
      onchange();
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }
  const hide = () => run(() => call(`/api/podcasts/${episode.podcast_id}/hide`, "POST"));
  const markPlayed = () => run(() => call(`/api/podcasts/episodes/${episode.id}/played`, "PUT", { on: true }));
  function open() {
    onclose();
    goto(`/podcasts/${episode.podcast_id}`);
  }

  const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
</script>

<ContextMenuShell {x} {y} {top} largeur={250} enLigne class="w-62.5" {onclose}>
    <button type="button" role="menuitem" class={ligne} onclick={hide}>
      <Icon icon="material-symbols:visibility-off-outline-rounded" width="17" class="opacity-60" />
      {$t("podcasts.hide_from_listen")}
    </button>
    <button type="button" role="menuitem" class={ligne} onclick={markPlayed}>
      <Icon icon="material-symbols:check-circle-outline-rounded" width="17" class="opacity-60" />
      {$t("podcasts.mark_played")}
    </button>
    <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
    <button type="button" role="menuitem" class={ligne} onclick={open}>
      <Icon icon="material-symbols:arrow-forward-rounded" width="17" class="opacity-60" />
      {$t("podcasts.open")}
    </button>
</ContextMenuShell>
