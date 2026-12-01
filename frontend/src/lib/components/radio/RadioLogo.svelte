<script lang="ts">
    // Logo d'une station sur fond clair (les logos sont souvent sombres et transparents), repris de la 0.4 :
    // celui gardé par le serveur, sinon son favicon (récupéré et gardé par le serveur, jamais
    // demandé par le navigateur à l'hébergeur de la station) ; à défaut, un dégradé et l'antenne.
    import Icon from "@iconify/svelte";
    import { coverUrl } from "$lib/utils/cover";

    let {
        path = null,
        favicon = null,
        src = null,
        icone = 18,
        class: classe = "",
    }: {
        /** Logo gardé en cache par le serveur (dossier des pochettes). */
        path?: string | null;
        /** Adresse du logo dans l'annuaire. */
        favicon?: string | null;
        /** Adresse déjà prête (image du média en cours). */
        src?: string | null;
        icone?: number;
        class?: string;
    } = $props();

    const sources = $derived(
        [
            src,
            coverUrl(path),
            favicon ? `/api/radios/logo?url=${encodeURIComponent(favicon)}` : null,
        ].filter((s): s is string => !!s),
    );
    // Source essayée ; d'autres sources repartent de la première.
    let essai = $derived.by(() => {
        void sources;
        return 0;
    });
    const courante = $derived(sources[essai] ?? null);
</script>

<span class="relative block overflow-hidden isolate {courante ? 'bg-white' : 'bg-linear-140 from-rose-500 to-orange-500'} {classe}">
    {#if courante}
        <img src={courante} alt="" loading="lazy" decoding="async" onerror={() => essai++} class="absolute inset-[12%] w-[76%] h-[76%] object-contain" />
    {:else}
        <span class="absolute inset-0 flex items-center justify-center text-white/90">
            <Icon icon="material-symbols:radio-rounded" width={icone} />
        </span>
    {/if}
    <span class="absolute inset-0 ring-1 ring-inset ring-black/8 dark:ring-white/8 pointer-events-none" style="border-radius: inherit"></span>
</span>
