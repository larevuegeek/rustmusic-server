<script lang="ts">
    // Une pochette du serveur (chemin du dossier des pochettes), servie par
    // GET /api/covers. Sans chemin, ou image introuvable : le disque par défaut.
    import { coverUrl } from "$lib/utils/cover";

    let {
        path = null,
        alt = "",
        size = "thumb",
        class: className = "",
    }: {
        path?: string | null;
        alt?: string;
        size?: "thumb" | "full" | "blur";
        class?: string;
    } = $props();

    const FALLBACK = "/images/no-cd.png";

    // Une nouvelle image : on réessaie
    let failed = $derived.by(() => {
        void path;
        return false;
    });

    const src = $derived(failed ? FALLBACK : (coverUrl(path, size) ?? FALLBACK));
</script>

<img {src} {alt} loading="lazy" decoding="async" class="object-cover {className}" onerror={() => (failed = true)} />
