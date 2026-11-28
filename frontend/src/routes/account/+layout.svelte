<script lang="ts">
	import favicon from '$lib/assets/favicon.svg';
    import StatuBar from "$lib/components/footer/StatuBar.svelte";
    import Header from "$lib/components/header/Header.svelte";
    import Player from "$lib/components/player/Player.svelte";
    import Sidebar from "$lib/components/sidebar/Sidebar.svelte";
	
	let { children } = $props();
</script>

<svelte:head><link rel="icon" href={favicon} /></svelte:head>
<main class="w-screen h-screen flex flex-col bg-gray-50/50 dark:bg-zinc-950 text-gray-900 dark:text-gray-100 overflow-hidden">
    <div class="flex grow">
        <Sidebar />
        <div class="grow w-full"> 
            <Header />

			{@render children()}
        </div>
    </div>
    <Player />
    <StatuBar />
</main>


