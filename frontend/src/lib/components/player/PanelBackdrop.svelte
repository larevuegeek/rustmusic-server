<script lang="ts">
    // Fond des panneaux du lecteur : pochette floutée par le serveur (sinon un dégradé), ou la
    // page en transparence. Large comme la fenêtre et calé sur un bord : le lecteur à gauche et
    // la file à droite en montrent chacun leur part, d'un seul tenant (#93, #94).
    import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
    import { player } from "#lib/stores/player/player.store.ts";
    import { ecoMode } from "#lib/stores/ui/ecoMode.store.ts";
    import { stageOnCover } from "#lib/stores/ui/nowPlayingStage.store.ts";

    let { side }: { side: "left" | "right" } = $props();

    const track = $derived($player.media ? null : ($player.queue[$player.index] ?? null));

    // Couleur de fond de repli, stable pour un même morceau
    const fallbackGradient = $derived.by(() => {
        const path = track?.path;
        if (!path) return "from-emerald-900/40 via-violet-900/30 to-blue-900/40";
        const hash = Array.from(path).reduce((acc, c) => acc + c.charCodeAt(0), 0);
        const palettes = [
            "from-emerald-700/40 via-teal-900/30 to-cyan-900/40",
            "from-violet-700/40 via-purple-900/30 to-fuchsia-900/40",
            "from-rose-700/40 via-pink-900/30 to-red-900/40",
            "from-amber-700/40 via-orange-900/30 to-red-900/40",
            "from-blue-700/40 via-indigo-900/30 to-purple-900/40",
            "from-emerald-700/40 via-green-900/30 to-lime-900/40",
        ];
        return palettes[hash % palettes.length];
    });
</script>

<div class="absolute top-0 bottom-0 w-screen -z-10 overflow-hidden pointer-events-none {side === 'left' ? 'left-0' : 'right-0'}" aria-hidden="true">
    {#if $ecoMode}
        <!-- Mode économe : fond uni, rien à flouter ni à laisser voir au travers. -->
        <div class="absolute inset-0 bg-[#0b0e0c]"></div>
    {:else if $stageOnCover}
        <div class="absolute inset-0 bg-neutral-900">
            {#if track?.thumbnail_path}
                <CoverImg path={track.thumbnail_path} size="blur" alt="" class="absolute -inset-10 w-[calc(100%+80px)] h-[calc(100%+80px)] scale-110 opacity-90 saturate-150" />
            {:else if $player.media?.image}
                <img src={$player.media.image} alt="" class="absolute -inset-10 w-[calc(100%+80px)] h-[calc(100%+80px)] object-cover scale-110 blur-[60px] opacity-80 saturate-150" />
            {:else}
                <div class="absolute inset-0 bg-linear-to-br {fallbackGradient}"></div>
                <div class="absolute -top-20 -left-20 w-96 h-96 rounded-full bg-white/10 blur-3xl"></div>
                <div class="absolute -bottom-20 -right-20 w-96 h-96 rounded-full bg-black/30 blur-3xl"></div>
            {/if}
        </div>
        <div class="absolute inset-0 bg-black/55"></div>
        <div class="absolute inset-0 bg-linear-to-b from-black/30 via-transparent to-black/40"></div>
    {:else}
        <div class="absolute inset-0 bg-[rgba(6,8,7,0.72)]"></div>
    {/if}
</div>
