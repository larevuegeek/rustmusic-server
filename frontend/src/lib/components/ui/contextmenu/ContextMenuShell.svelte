<script lang="ts">
  // Socle commun des menus contextuels (« … », clic droit), comme ceux de la 0.4 :
  // - porté vers `body` : une carte de carrousel ou de grille (content-visibility,
  //   flou, transformation) rognerait le menu ou piégerait son `fixed` et son `z-index` ;
  // - recalé dans la fenêtre d'après sa hauteur mesurée (un sous-menu qui s'ouvre le fait grandir) ;
  // - fermé par un clic à côté (le clic droit compris, sinon un second clic droit
  //   laisserait passer celui du navigateur) et par Échap.
  import type { Snippet } from "svelte";

  import { t } from "$lib/i18n/i18n";
  import { portal } from "$lib/utils/portal";

  let {
    x,
    y,
    top = y,
    largeur,
    placement = "flip",
    defilant = false,
    enLigne = false,
    class: classe = "",
    onclose,
    children,
  }: {
    x: number;
    y: number;
    /** Bord haut de l'ancre (`flip`) : le menu s'ouvre au-dessus quand la place manque en bas. */
    top?: number;
    /** Largeur du menu (px), pour le garder dans la fenêtre ; la classe de largeur va dans `class`. */
    largeur: number;
    /**
     * `flip` : sous le point, ou au-dessus de l'ancre quand la place manque ;
     * `clamp` : rabattu contre le bord (menus à sous-menu, qui défilent au besoin).
     */
    placement?: "flip" | "clamp";
    /** Menu long : il défile plutôt que de sortir de la fenêtre. */
    defilant?: boolean;
    /** Police des pages en ligne (radios, podcasts). */
    enLigne?: boolean;
    class?: string;
    onclose: () => void;
    children: Snippet;
  } = $props();

  let hauteur = $state(0);
  const menuStyle = $derived.by(() => {
    const posX = Math.max(8, Math.min(x, window.innerWidth - largeur - 8));
    const posY =
      placement === "clamp"
        ? Math.max(8, Math.min(y, window.innerHeight - hauteur - 8))
        : y + hauteur > window.innerHeight - 8
          ? Math.max(8, top - hauteur)
          : y;
    return `left: ${posX}px; top: ${posY}px;`;
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div use:portal class={enLigne ? "en-ligne" : undefined}>
  <button type="button" class="fixed inset-0 z-9998 cursor-default" onclick={onclose}
          oncontextmenu={(e) => { e.preventDefault(); onclose(); }} aria-label={$t("menu.close_menu")}></button>

  <div role="menu" tabindex="-1" oncontextmenu={(e) => e.preventDefault()}
       class="fixed z-9999 py-1.5 bg-(--rg-carte) dark:bg-(--rg-s2) border border-(--rg-bd) dark:border-[#2a312d]
              rounded-xl shadow-[0_18px_40px_rgba(0,0,0,0.18)] dark:shadow-[0_18px_40px_rgba(0,0,0,0.6)]
              {defilant ? 'overflow-x-hidden overflow-y-auto scrollbar-app max-h-[calc(100vh-16px)]' : 'overflow-hidden'} {classe}"
       style={menuStyle} bind:clientHeight={hauteur}>
    {@render children()}
  </div>
</div>
