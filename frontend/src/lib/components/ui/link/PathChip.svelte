<script lang="ts">
  // Chemin en police mono avec « copier » (0.4). Le client web n'a pas accès à
  // l'explorateur du serveur : « ouvrir le dossier » de la 0.4 n'a pas d'équivalent ici.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";

  let { chemin }: { chemin: string } = $props();

  async function copyPath() {
    try {
      await navigator.clipboard.writeText(chemin);
      toasts.push({ type: "success", title: $t("album_view.copy_path"), message: $t("common.copied") });
    } catch {
      // Presse-papiers refusé (page non sécurisée) : rien à copier, le chemin reste lisible.
    }
  }

  const bouton = "w-6 h-6 shrink-0 flex items-center justify-center rounded-md cursor-pointer transition-colors text-(--rg-mu2) hover:bg-(--rg-s2) hover:text-(--rg-tx)";
</script>

<div class="h-7.5 max-w-full min-w-0 pl-2 pr-1.5 flex items-center gap-1.5 rounded-lg border bg-(--rg-carte) border-(--rg-bd)">
  <Icon icon="material-symbols:folder-outline-rounded" width="16" class="shrink-0 text-(--rg-mu2)" />
  <span class="font-mono text-xs truncate min-w-0 text-(--rg-tx2)" title={chemin}>{chemin}</span>
  <button type="button" class={bouton} title={$t("album_view.copy_path")} aria-label={$t("album_view.copy_path")} onclick={copyPath}>
    <Icon icon="material-symbols:content-copy-outline-rounded" width="15" />
  </button>
</div>
