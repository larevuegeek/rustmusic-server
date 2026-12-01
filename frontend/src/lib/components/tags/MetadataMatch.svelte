<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";

    import Button from "$lib/components/ui/button/Button.svelte";
    import { sendJson } from "$lib/api/json";
    import type { AlbumHit, MatchProposal, MetadataSource, TagField } from "$lib/types/response/tags";

    // Associe les morceaux de l'atelier aux pistes d'un album Deezer ou MusicBrainz.
    type LocalTrack = { index: number; title: string; track_number: number | null; duration: number | null };
    let { query, tracks, onapply }: {
        query: string;
        tracks: LocalTrack[];
        onapply: (updates: { index: number; values: Partial<Record<TagField, string>> }[]) => void;
    } = $props();

    let source = $state<MetadataSource>("deezer");
    let text = $state(untrack(() => query));
    let hits = $state<AlbumHit[]>([]);
    let proposal = $state<MatchProposal | null>(null);
    let accepted = $state<Set<number>>(new Set());
    let loading = $state(false);
    let error = $state<string | null>(null);

    async function search(event?: SubmitEvent) {
        event?.preventDefault();
        loading = true;
        proposal = null;
        const { result, error: e } = await sendJson<AlbumHit[]>(`/api/tags/metadata/albums?source=${source}&q=${encodeURIComponent(text)}&limit=10`);
        hits = result?.data ?? [];
        error = e;
        loading = false;
    }

    async function choose(hit: AlbumHit) {
        loading = true;
        const { result, error: e } = await sendJson<MatchProposal>(`/api/tags/metadata/albums/${encodeURIComponent(hit.id)}/match`, "POST", { source, tracks });
        proposal = result?.data ?? null;
        error = e;
        // Les appariements sûrs sont cochés d'office
        accepted = new Set((proposal?.matches ?? []).filter((m) => m.confidence === "sure" && m.remote_key != null).map((m) => m.local_index));
        loading = false;
    }

    function remote(key: number | null) {
        return proposal?.album.tracks.find((t) => t.key === key) ?? null;
    }

    function apply() {
        if (!proposal) return;
        const album = proposal.album;
        onapply(
            proposal.matches
                .filter((m) => accepted.has(m.local_index))
                .flatMap((m) => {
                    const t = remote(m.remote_key);
                    if (!t) return [];
                    const values: Partial<Record<TagField, string>> = {
                        title: t.title,
                        artist: t.artist,
                        album: album.title,
                        album_artist: album.artist,
                        track_number: String(t.position),
                        disc_number: String(t.disc),
                        total_tracks: String(album.tracks.filter((x) => x.disc === t.disc).length),
                    };
                    if (album.year) values.year = album.year;
                    if (album.genre) values.genre = album.genre;
                    if (t.composer) values.composer = t.composer;
                    return [{ index: m.local_index, values }];
                }),
        );
    }

    $effect(() => {
        untrack(() => search());
    });
</script>

<section class="flex flex-col gap-3 p-4 rounded-xl border border-neutral-200/60 dark:border-neutral-800/60">
    <form class="flex gap-2" onsubmit={search}>
        <select bind:value={source} class="px-2 rounded-lg text-xs bg-neutral-100 dark:bg-neutral-800">
            <option value="deezer">Deezer</option>
            <option value="musicbrainz">MusicBrainz</option>
        </select>
        <input bind:value={text} class="flex-1 px-3 py-1.5 text-sm rounded-lg bg-neutral-100 dark:bg-neutral-800 outline-none" placeholder={$t("ui.artiste_album")} />
        <button type="submit" class="px-3 rounded-lg bg-emerald-500/10 text-emerald-600 cursor-pointer" aria-label={$t("search.label")}>
            <Icon icon={loading ? "lucide:loader-circle" : "lucide:search"} width={14} class={loading ? "animate-spin" : ""} />
        </button>
    </form>

    {#if error}<p class="text-xs text-red-500">{error}</p>{/if}

    {#if proposal}
        <div class="flex items-center gap-3">
            {#if proposal.album.cover}<img src={proposal.album.cover} alt="" class="w-12 h-12 rounded-lg object-cover" />{/if}
            <div class="flex-1 min-w-0 text-sm"><p class="font-semibold truncate">{proposal.album.title}</p><p class="text-xs text-neutral-500 truncate">{proposal.album.artist}{proposal.album.year ? ` · ${proposal.album.year}` : ""}</p></div>
            <Button label={$t("profil.back")} variant="ghost" onclick={() => (proposal = null)} />
            <Button label={$t("server.tags_apply_n", { n: accepted.size })} icon="lucide:check" disabled={!accepted.size} onclick={apply} />
        </div>
        <ul class="flex flex-col text-xs">
            {#each proposal.matches as m (m.local_index)}
                {@const found = remote(m.remote_key)}
                <li class="flex items-center gap-2 py-1.5 border-t border-neutral-200/60 dark:border-neutral-800/60">
                    <input type="checkbox" class="accent-emerald-500" disabled={!found} checked={accepted.has(m.local_index)}
                           onchange={(e) => { const next = new Set(accepted); if (e.currentTarget.checked) next.add(m.local_index); else next.delete(m.local_index); accepted = next; }} />
                    <span class="flex-1 truncate text-neutral-500">{tracks[m.local_index]?.title || "—"}</span>
                    <Icon icon="lucide:arrow-right" width={12} class="text-neutral-400" />
                    <span class="flex-1 truncate">{found ? `${found.position}. ${found.title}` : $t("msg.aucune_piste")}</span>
                    <span class="w-16 text-right {m.confidence === 'sure' ? 'text-emerald-500' : m.confidence === 'doubtful' ? 'text-amber-500' : 'text-neutral-400'}">
                        {m.confidence === "sure" ? $t("msg.sur") : m.confidence === "doubtful" ? "douteux" : $t("msg.ecarte")}
                    </span>
                </li>
            {/each}
        </ul>
    {:else}
        <ul class="grid grid-cols-1 sm:grid-cols-2 gap-1">
            {#each hits as hit (hit.id)}
                <li>
                    <button type="button" onclick={() => choose(hit)} class="w-full flex items-center gap-3 p-2 rounded-lg text-left hover:bg-neutral-100 dark:hover:bg-white/5 cursor-pointer">
                        {#if hit.cover}<img src={hit.cover} alt="" class="w-10 h-10 rounded object-cover" loading="lazy" />{:else}<div class="w-10 h-10 rounded bg-neutral-100 dark:bg-neutral-800"></div>{/if}
                        <span class="min-w-0 text-xs"><span class="block font-medium truncate">{hit.title}</span><span class="block text-neutral-500 truncate">{hit.artist} · {$t("server.tags_match_tracks", { n: hit.track_count })}{hit.detail ? ` · ${hit.detail}` : ""}</span></span>
                    </button>
                </li>
            {:else}
                {#if !loading}<li class="text-xs text-neutral-500">{$t("source.no_result")}</li>{/if}
            {/each}
        </ul>
    {/if}
</section>
