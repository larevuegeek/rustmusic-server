<script lang="ts">
  // Image cliquable ouverte en plein écran, où l'on zoome : molette (autour du curseur),
  // pincement, double-clic, boutons et touches + / - / 0 ; glisser pour se déplacer.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { fade, scale as scaleIn } from "svelte/transition";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";

  import type { Snippet } from "svelte";

  let {
    src = "",
    path = "",
    alt = "Image",
    width = 96,
    class: className = "",
    hint = false,
    children,
  }: {
    src?: string;
    path?: string;
    alt?: string;
    width?: number;
    /** Classes du bouton déclencheur (`block w-full h-full` pour remplir son cadre). */
    class?: string;
    /** Loupe au survol, pour dire que l'image s'agrandit. */
    hint?: boolean;
    children?: Snippet;
  } = $props();

  const MIN = 1;
  const MAX = 8;

  let open = $state(false);
  let zoom = $state(1);
  let tx = $state(0);
  let ty = $state(0);
  let dragging = $state(false);
  let stage = $state<HTMLDivElement | null>(null);

  function openViewer() {
    zoom = 1;
    tx = ty = 0;
    open = true;
  }
  function close() { open = false; }

  // Le point (px, py), écart au centre de l'écran, reste sous le curseur.
  function zoomAt(next: number, px = 0, py = 0) {
    const z = Math.min(MAX, Math.max(MIN, next));
    if (z === MIN) {
      tx = ty = 0;
    } else {
      tx = px - ((px - tx) * z) / zoom;
      ty = py - ((py - ty) * z) / zoom;
    }
    zoom = z;
  }
  function fromCenter(x: number, y: number): [number, number] {
    const r = stage!.getBoundingClientRect();
    return [x - (r.left + r.width / 2), y - (r.top + r.height / 2)];
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    zoomAt(zoom * Math.exp(-e.deltaY * 0.0015), ...fromCenter(e.clientX, e.clientY));
  }

  function onDblClick(e: MouseEvent) {
    zoomAt(zoom > 1 ? 1 : 2.5, ...fromCenter(e.clientX, e.clientY));
  }

  // Glisser à un doigt ou à la souris ; pincer à deux doigts.
  const pointers = new Map<number, { x: number; y: number }>();
  let pinch = $state<{ dist: number; zoom: number } | null>(null);
  let moved = false;
  const distance = () => {
    const [a, b] = [...pointers.values()];
    return Math.hypot(a.x - b.x, a.y - b.y);
  };

  function onPointerDown(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    moved = false;
    if (pointers.size === 2) pinch = { dist: distance(), zoom };
    dragging = pointers.size === 1 && zoom > 1;
  }

  function onPointerMove(e: PointerEvent) {
    const prev = pointers.get(e.pointerId);
    if (!prev) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pinch && pointers.size === 2) {
      const [a, b] = [...pointers.values()];
      zoomAt(pinch.zoom * (distance() / pinch.dist), ...fromCenter((a.x + b.x) / 2, (a.y + b.y) / 2));
      moved = true;
    } else if (dragging) {
      tx += e.clientX - prev.x;
      ty += e.clientY - prev.y;
      moved ||= Math.abs(e.clientX - prev.x) + Math.abs(e.clientY - prev.y) > 2;
    }
  }

  function onPointerUp(e: PointerEvent) {
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinch = null;
    dragging = pointers.size === 1 && zoom > 1;
  }

  // Un clic à côté de l'image ferme, pas la fin d'un glisser.
  function onStageClick(e: MouseEvent) {
    if (!moved && e.target === e.currentTarget) close();
  }

  function onKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") close();
    else if (e.key === "+" || e.key === "=") zoomAt(zoom * 1.5);
    else if (e.key === "-") zoomAt(zoom / 1.5);
    else if (e.key === "0") zoomAt(1);
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        if (node.parentNode) node.parentNode.removeChild(node);
      }
    };
  }

  // La molette doit pouvoir empêcher le défilement de la page : écouteur non passif.
  $effect(() => {
    if (!stage) return;
    const el = stage;
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  });

  const ctrl = "w-9 h-9 rounded-full flex items-center justify-center cursor-pointer text-white/80 hover:text-white hover:bg-white/15 transition-colors disabled:opacity-30 disabled:cursor-default";
</script>

<svelte:window onkeydown={onKeydown} />

<button type="button" class="group relative cursor-zoom-in {className}" onclick={openViewer} aria-label={$t("ui.agrandir_l_image")}>
  {#if children}
    {@render children()}
  {:else}
    <img {src} {alt} loading="lazy" class="rounded" {width} />
  {/if}
  {#if hint}
    <span class="absolute inset-0 flex items-center justify-center bg-black/0 group-hover:bg-black/25 transition-colors pointer-events-none">
      <span class="w-11 h-11 rounded-full flex items-center justify-center bg-black/55 text-white backdrop-blur-sm
                   opacity-0 scale-90 group-hover:opacity-100 group-hover:scale-100 transition-all">
        <Icon icon="lucide:zoom-in" width={20} />
      </span>
    </span>
  {/if}
</button>

{#if open}
  <div use:portal class="fixed inset-0" style="z-index: 9998;" role="dialog" aria-modal="true" aria-label={alt}>
    <div class="absolute inset-0 bg-black/90 backdrop-blur-xl" transition:fade={{ duration: 150 }}></div>

    <!-- Scène : reçoit molette, glisser et pincement -->
    <div
      bind:this={stage}
      role="presentation"
      class="absolute inset-0 grid place-items-center p-8 overflow-hidden touch-none select-none
             {zoom > 1 ? (dragging ? 'cursor-grabbing' : 'cursor-grab') : ''}"
      onclick={onStageClick}
      ondblclick={onDblClick}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      ondragstart={(e) => e.preventDefault()}
    >
      <div
        class="will-change-transform {dragging || pinch ? '' : 'transition-transform duration-150 ease-out'}"
        style="transform: translate({tx}px, {ty}px) scale({zoom})"
      >
        <div transition:scaleIn={{ duration: 200, start: 0.92 }}>
          {#if path}
            <CoverImg {path} {alt} size="full" class="max-w-[90vw] max-h-[82vh] w-auto h-auto rounded-2xl shadow-2xl shadow-black/50" />
          {:else}
            <img {src} {alt} class="max-w-[90vw] max-h-[82vh] w-auto h-auto rounded-2xl shadow-2xl shadow-black/50" />
          {/if}
        </div>
      </div>
    </div>

    <button type="button" class="absolute top-4 right-4 {ctrl} bg-white/10" onclick={close} aria-label={$t("ui.fermer_l_image")} title={$t("ui.fermer_l_image")}>
      <Icon icon="lucide:x" width={20} />
    </button>

    <div class="absolute bottom-6 left-1/2 -translate-x-1/2 flex items-center gap-1 px-2 py-1.5 rounded-full bg-black/60 ring-1 ring-white/10 backdrop-blur-md"
         transition:fade={{ duration: 150 }}>
      <button type="button" class={ctrl} onclick={() => zoomAt(zoom / 1.5)} disabled={zoom <= MIN} aria-label={$t("ui.zoom_arriere")} title={$t("ui.zoom_arriere")}>
        <Icon icon="lucide:zoom-out" width={18} />
      </button>
      <span class="w-14 text-center text-xs font-semibold tabular-nums text-white/80">{Math.round(zoom * 100)} %</span>
      <button type="button" class={ctrl} onclick={() => zoomAt(zoom * 1.5)} disabled={zoom >= MAX} aria-label={$t("ui.zoom_avant")} title={$t("ui.zoom_avant")}>
        <Icon icon="lucide:zoom-in" width={18} />
      </button>
      <button type="button" class={ctrl} onclick={() => zoomAt(1)} disabled={zoom === 1} aria-label={$t("ui.ajuster_a_l_ecran")} title={$t("ui.ajuster_a_l_ecran")}>
        <Icon icon="lucide:maximize" width={16} />
      </button>
    </div>
  </div>
{/if}
