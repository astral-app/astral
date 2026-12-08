<script lang="ts">
	import ExamplesMenu, { type ExampleEntry } from "./ExamplesMenu.svelte";
	import { exampleDescriptions, examples } from "./examples.ts";
	import type { Session } from "./session.svelte.ts";
	import { BUILT_IN_THEMES, MODES, type Studio } from "./studio.svelte.ts";

	let {
		session,
		studio,
		format,
		pickExample,
		pickTheme,
		reset,
		exportAddon,
	}: {
		session: Session;
		studio: Studio;
		format: () => void;
		pickExample: (name: string) => void;
		pickTheme: (id: string) => void;
		reset: () => void;
		exportAddon: () => void;
	} = $props();

	let copied = $state(false);

	const isPlugin = $derived(studio.mode === "plugin");
	const menu = $derived.by(() => {
		if (studio.mode === "plugin") {
			const entries: ExampleEntry[] = Object.keys(examples).map((name) => ({ name, description: exampleDescriptions[name], kinds: ["Code", "Blueprint"] }));
			return { title: "Examples", heading: "Open an example plugin", entries, pick: (entry: ExampleEntry) => pickExample(entry.name) };
		}
		if (studio.mode === "theme") {
			const entries: ExampleEntry[] = BUILT_IN_THEMES.map((name) => ({ name }));
			return { title: "Start from a theme", heading: "Start from a built-in theme", entries, pick: (entry: ExampleEntry) => pickTheme(entry.name) };
		}
		return { title: "Examples", heading: "", entries: [], pick: () => {} };
	});

	async function share() {
		format();
		await session.share();
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}
</script>

<header class="toolbar">
	<h1><a href="/">astral</a> playground</h1>
	<nav class="mode-tabs" aria-label="Addon type">
		{#each MODES as { mode, label } (mode)}
			<button type="button" class:active={studio.mode === mode} onclick={() => (studio.mode = mode)}>{label}</button>
		{/each}
	</nav>
	<a class="link" href="/docs/">SDK reference</a>
	<div class="examples-menu"><ExamplesMenu {...menu} /></div>
	{#if isPlugin}
		<label class="live"><input type="checkbox" bind:checked={session.live} /> Live</label>
		<button type="button" title="Format (⌘S)" onclick={format}>Format</button>
		<button type="button" disabled={!session.ready} onclick={() => session.run()}>{session.ready ? "Run" : "Loading…"}</button>
	{/if}
	<button type="button" onclick={reset}>Reset</button>
	{#if isPlugin}<button type="button" onclick={share}>{copied ? "Copied" : "Copy link"}</button>{/if}
	<button type="button" onclick={exportAddon}>Export</button>
</header>
