<script lang="ts">
	import Console from "./Console.svelte";
	import Phone from "./Phone.svelte";
	import Toolbar from "./Toolbar.svelte";
	import CodeEditor from "./editor/CodeEditor.svelte";
	import { Layout, dragHandle } from "./layout.svelte.ts";
	import { Session, fetchText } from "./session.svelte.ts";
	import { HINTS, VIEWS, Studio } from "./studio.svelte.ts";
	import FontPackBuilder from "./studio/FontPackBuilder.svelte";
	import IconPackBuilder from "./studio/IconPackBuilder.svelte";
	import ThemeBuilder from "./studio/ThemeBuilder.svelte";

	const SCREENS = [
		{ route: "chat", label: "Chat" },
		{ route: "members", label: "Members" },
		{ route: "profile", label: "Profile" },
		{ route: "settings", label: "Settings" },
	];

	const session = new Session();
	const studio = new Studio();
	const layout = new Layout();

	let editor = $state<CodeEditor>();
	let workspace = $state<HTMLElement>();
	let top = $state<HTMLElement>();

	session.load();
	studio.load(fetchText);

	$effect(() => {
		document.body.dataset.mode = studio.mode;
		document.body.dataset.view = studio.currentView;
		document.body.dataset.panel = layout.panelHidden ? "hidden" : "shown";
		document.body.classList.toggle("resizing", layout.resizing);
	});

	$effect(() => {
		void JSON.stringify(studio.theme);
		const timeout = setTimeout(() => studio.persist(), 400);
		return () => clearTimeout(timeout);
	});

	$effect(() => {
		void JSON.stringify(studio.iconPack.aliases);
		void Object.keys(studio.iconPack.icons).join();
		studio.syncIcons();
	});

	$effect(() => {
		const mode = studio.mode;
		if (mode === "icon-pack") session.navigate("icons");
		else if (session.route === "icons" || mode !== "plugin") session.navigate("chat");
	});

	function format() {
		editor?.replace(session.formatted());
		session.run();
	}

	function reset() {
		if (studio.mode === "plugin") session.reset();
		else studio.reset();
	}

	function exportAddon() {
		if (studio.mode !== "plugin") return studio.exportAddon();
		const name = prompt("Plugin name", "My Plugin");
		if (!name) return;
		format();
		session.exportPlugin(name);
	}

	function keydown(event: KeyboardEvent) {
		if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "j") {
			event.preventDefault();
			layout.togglePanel();
		}
	}

	const editorDrag = dragHandle(
		(event) => top && layout.resizeEditor(event.clientX, top.getBoundingClientRect()),
		() => layout.save(),
		(active) => (layout.resizing = active),
	);

	const panelDrag = dragHandle(
		(event) => workspace && layout.resizePanel(event.clientY, workspace.getBoundingClientRect()),
		() => layout.save(),
		(active) => (layout.resizing = active),
	);
</script>

<svelte:window onkeydown={keydown} />

<Toolbar {session} {studio} {format} pickExample={(name) => session.loadExample(name)} pickTheme={(id) => studio.startFromTheme(id, fetchText)} {reset} {exportAddon} />

<main
	class="workspace"
	bind:this={workspace}
	style:--panel-height="{layout.panelHeight}px"
	style:--editor-column={layout.editorWidth ? `${layout.editorWidth}px` : undefined}
	style:--device-column={layout.editorWidth ? "minmax(300px, 1fr)" : undefined}
>
	<div class="workspace-top" bind:this={top}>
		<section class="editor">
			<nav class="pane-tabs" aria-label="View">
				{#each VIEWS[studio.mode] as { view, label } (view)}
					<button type="button" class:active={studio.currentView === view} onclick={() => studio.setView(view)}>{label}</button>
				{/each}
			</nav>
			{#if studio.currentView === "code"}
				<div class="pane">
					<CodeEditor
						bind:this={editor}
						bind:value={session.source}
						entries={session.entries}
						problems={session.problems}
						oninput={(value) => session.edited(value)}
						onrun={() => session.run()}
						onformat={format}
					/>
				</div>
			{:else if studio.currentView === "toml"}
				<div class="pane">
					<textarea class="toml-source" class:invalid={studio.themeInvalid} spellcheck="false" aria-label="Theme TOML" value={studio.themeText} oninput={(event) => studio.editThemeText(event.currentTarget.value)}></textarea>
				</div>
			{:else}
				<div class="pane builder">
					{#if studio.mode === "theme"}
						<ThemeBuilder theme={studio.theme} palette={studio.palette} />
					{:else if studio.mode === "icon-pack"}
						<IconPackBuilder pack={studio.iconPack} />
					{:else if studio.mode === "font-pack"}
						<FontPackBuilder pack={studio.fontPack} />
					{/if}
				</div>
			{/if}
		</section>
		<div
			class="splitter splitter-vertical"
			role="separator"
			aria-orientation="vertical"
			aria-label="Resize editor"
			title="Drag to resize, double-click to reset"
			ondblclick={() => layout.resetEditor()}
			{@attach editorDrag}
		></div>
		<section class="device">
			<nav class="screen-tabs" aria-label="Screen">
				{#each SCREENS as { route, label } (route)}
					<button type="button" class:active={session.route.split("/")[0] === route} onclick={() => session.navigate(route)}>{label}</button>
				{/each}
				{#if studio.mode === "icon-pack"}
					<button type="button" class:active={session.route === "icons"} onclick={() => session.navigate("icons")}>Icons</button>
				{/if}
			</nav>
			<Phone {session} {studio} />
			<p class="hint">{HINTS[studio.mode]}</p>
		</section>
	</div>
	<div class="splitter splitter-horizontal" role="separator" aria-orientation="horizontal" aria-label="Resize panel" {@attach panelDrag}></div>
	<Console {session} hidden={layout.panelHidden} toggle={() => layout.togglePanel()} reveal={(line) => editor?.reveal(line)} />
</main>
