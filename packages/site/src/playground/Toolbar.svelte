<script lang="ts">
	import { glass } from "@surdeddd/liquidglass/svelte";
	import Button from "../ui/Button.svelte";
	import Segmented from "../ui/Segmented.svelte";
	import Toggle from "../ui/Toggle.svelte";
	import { BAR } from "../ui/glass.ts";
	import ExamplesMenu, { type ExampleEntry } from "./ExamplesMenu.svelte";
	import { exampleDescriptions, examples } from "./examples.ts";
	import type { Session } from "./session.svelte.ts";
	import { BUILT_IN_THEMES, MODES, type Studio } from "./studio.svelte.ts";

	let {
		session,
		studio,
		title,
		format,
		pickExample,
		pickTheme,
		reset,
		exportAddon,
	}: {
		session: Session;
		studio: Studio;
		title: string;
		format: () => void;
		pickExample: (name: string) => void;
		pickTheme: (id: string) => void;
		reset: () => void;
		exportAddon: () => void;
	} = $props();

	let copied = $state(false);
	let pushed = $state<"idle" | "pushing" | "done" | "failed">("idle");

	const isPlugin = $derived(studio.mode === "plugin");
	const modes = MODES.map(({ mode, label }) => ({ value: mode, label }));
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

	async function pushToDevice() {
		format();
		pushed = "pushing";
		pushed = (await session.pushToDevice(title)) ? "done" : "failed";
		setTimeout(() => (pushed = "idle"), 1500);
	}

	async function share() {
		format();
		await session.share(title);
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}
</script>

<header class="toolbar" {@attach glass(BAR)}>
	<h1><a href="/"><img src="/favicon.svg" alt="" />astral</a><span>playground</span></h1>
	<Segmented label="Addon type" items={modes} value={studio.mode} select={(mode) => (studio.mode = mode)} />
	<a class="link" href="/docs/">SDK reference</a>
	<ExamplesMenu {...menu} />
	{#if isPlugin}
		<Toggle bind:checked={session.live} label="Live" />
		<Button title="Format (⌘S)" onclick={format}>Format</Button>
		<Button tone="primary" disabled={!session.ready} onclick={() => session.run()}>{session.ready ? "Run" : "Loading…"}</Button>
	{/if}
	<Button onclick={reset}>Reset</Button>
	{#if isPlugin}<Button onclick={share}>{copied ? "Copied" : "Copy link"}</Button>{/if}
	{#if isPlugin}<Button title="Push to a device running cargo astral dev bridge" disabled={pushed === "pushing"} onclick={pushToDevice}>{{ idle: "Push to device", pushing: "Pushing…", done: "Pushed", failed: "Not pushed" }[pushed]}</Button>{/if}
	<Button onclick={exportAddon}>Export</Button>
</header>
