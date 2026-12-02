<script lang="ts">
    // `miroir` : le disque déborde à droite (bandeau de l'accueil) au lieu de la gauche.
    let { miroir = false, class: classe = "min-h-95" }: { miroir?: boolean; class?: string } = $props();

    // Sillons, reflets irisés et bord du disque
    const vinyl = [
        "radial-gradient(circle at center, transparent 0 96%, rgba(255,255,255,0.18) 96.4% 97%, rgba(0,0,0,0.3) 97.4% 100%)",
        "repeating-radial-gradient(circle at center, rgba(255,255,255,0.06) 0 1px, transparent 1px 4px)",
        "conic-gradient(from 0deg, transparent 0deg 30deg, #00C9508C 58deg, rgba(255,255,255,0.85) 72deg, rgba(120,190,255,0.35) 86deg, transparent 112deg 205deg, #00C9508C 232deg, rgba(255,255,255,0.5) 246deg, rgba(120,190,255,0.25) 258deg, transparent 285deg 360deg)",
        "#151716",
    ].join(", ");
</script>

<!-- Visuel de l'écran de bienvenue : un disque qui miroite et ses cercles -->
<div aria-hidden="true" class="relative h-full overflow-hidden pointer-events-none select-none {classe} {miroir ? '-scale-x-100' : ''}">
    <div class="absolute left-15 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full size-130 bg-[radial-gradient(circle,rgb(0_201_80/0.3)_0%,transparent_66%)]"></div>
    <div class="absolute left-12.5 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full border size-165 border-green-500/30"></div>
    <div class="absolute left-12.5 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full border size-195 border-green-500/15"></div>

    <div class="absolute top-1/2 -translate-y-1/2 -left-57.5 size-140">
        <div class="install-disc size-full rounded-full flex items-center justify-center border border-white/25 shadow-[0_40px_90px_rgba(0,0,0,0.75)]" style="background: {vinyl}">
            <div class="size-[34%] rounded-full flex items-center justify-center border border-white/20 bg-[radial-gradient(circle_at_center,#0B0C0C_0_56%,rgba(255,255,255,0.22)_58%_60%,#1A1C1B_62%_100%)]">
                <div class="size-[40%] rounded-full bg-[#0A0B0B] border border-green-500/55"></div>
            </div>
        </div>
    </div>
</div>
