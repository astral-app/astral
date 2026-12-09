<script lang="ts">
	import Console from "./Console.svelte";
	import Flow from "./flow/Flow.svelte";
	import Phone from "./Phone.svelte";
	import Toolbar from "./Toolbar.svelte";
	import CodeEditor from "./editor/CodeEditor.svelte";
	import { Layout, dragHandle } from "./layout.svelte.ts";
	import { Session, fetchText } from "./session.svelte.ts";
	import { HINTS, VIEWS, Studio } from "./studio.svelte.ts";
	import EmojiPackBuilder from "./studio/EmojiPackBuilder.svelte";
	import FontPackBuilder from "./studio/FontPackBuilder.svelte";
	import IconPackBuilder from "./studio/IconPackBuilder.svelte";
	import ThemeBuilder from "./studio/ThemeBuilder.svelte";
	import Panel from "../ui/Panel.svelte";
	import Segmented from "../ui/Segmented.svelte";
	import Dialogs from "./workspace/Dialogs.svelte";
	import Sidebar from "./workspace/Sidebar.svelte";
	import { Workspace } from "./workspace/workspace.svelte.ts";

	const SCREENS = [
		{ value: "chat", label: "Chat" },
		{ value: "home", label: "Home" },
		{ value: "members", label: "Members" },
		{ value: "profile", label: "Profile" },
		{ value: "settings", label: "Settings" },
	];

	const session = new Session();
	const studio = new Studio();
	const layout = new Layout();
	const workspace = new Workspace(session);

	let editor = $state<CodeEditor>();
	let workspaceElement = $state<HTMLElement>();
	let top = $state<HTMLElement>();
	let editorPanel = $state<HTMLElement>();

	session.load();
	workspace.start();
	studio.load();

	$effect(() => {
		document.body.dataset.mode = studio.mode;
		document.body.dataset.view = studio.currentView;
		document.body.dataset.device = layout.deviceHidden ? "hidden" : "shown";
		document.body.dataset.panel = layout.panelClosed ? "closed" : layout.panelHidden ? "hidden" : "shown";
		document.body.dataset.sidebar = studio.mode !== "plugin" ? "hidden" : workspace.sidebar ? "shown" : "collapsed";
		document.body.classList.toggle("resizing", layout.resizing);
	});

	$effect(() => {
		void workspace.collections.changes;
		workspace.cloud.schedule();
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

	async function save() {
		format();
		await workspace.save();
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
		if (!(event.metaKey || event.ctrlKey) || event.defaultPrevented) return;
		const key = event.key.toLowerCase();
		if (key === "j") {
			event.preventDefault();
			layout.togglePanel();
		} else if (key === "b" && event.altKey) {
			event.preventDefault();
			layout.toggleDevice();
		} else if (key === "b" && studio.mode === "plugin") {
			event.preventDefault();
			workspace.toggleSidebar();
		} else if (key === "s" && studio.mode === "plugin") {
			event.preventDefault();
			void save();
		}
	}

	const editorDrag = dragHandle({
		start: () => top && { bounds: top.getBoundingClientRect(), left: editorPanel?.getBoundingClientRect().left },
		move: (event, { bounds, left }) => layout.resizeEditor(event.clientX, bounds, left),
		end: () => layout.save(),
		active: (active) => (layout.resizing = active),
	});

	const panelDrag = dragHandle({
		start: () => workspaceElement?.getBoundingClientRect(),
		move: (event, bounds) => layout.resizePanel(event.clientY, bounds),
		end: () => layout.save(),
		active: (active) => (layout.resizing = active),
	});
</script>

<svelte:window onkeydown={keydown} />

<Toolbar {session} {studio} title={workspace.title} {format} pickExample={(name) => workspace.openExample(name)} pickTheme={(id) => studio.startFromTheme(id, fetchText)} {reset} {exportAddon} />

<main
	class="workspace"
	bind:this={workspaceElement}
	style:--panel-height="{layout.panelHeight}px"
	style:--editor-column={layout.editorWidth ? `${layout.editorWidth}px` : undefined}
	style:--device-column={layout.editorWidth ? "minmax(300px, 1fr)" : undefined}
>
	<div class="workspace-top" bind:this={top}>
		{#if studio.mode === "plugin"}
			<Sidebar {workspace} />
			<div class="splitter-gap"></div>
		{/if}
		<Panel class="editor" bind:element={editorPanel}>
			<div class="pane-tabs">
				<Segmented label="View" size="small" items={VIEWS[studio.mode].map(({ view, label }) => ({ value: view, label }))} value={studio.currentView} select={(view) => studio.setView(view)} />
				{#if studio.mode === "plugin"}
					<span class="file-title" title={workspace.dirty ? "Unsaved changes" : "Saved"}>{workspace.title}{#if workspace.dirty}<span class="dirty-dot"></span>{/if}</span>
					<button class="glass-button small" title="Save (⌘S)" disabled={!workspace.dirty && workspace.collections.open !== null} onclick={save}>{workspace.collections.open ? "Save" : "Save as…"}</button>
				{/if}
			</div>
			{#if studio.currentView === "code"}
				<div class="pane">
					<CodeEditor
						bind:this={editor}
						bind:value={session.source}
						entries={session.entries}
						problems={session.problems}
						oninput={(value) => session.edited(value)}
						onrun={() => session.run()}
						onformat={() => (studio.mode === "plugin" ? void save() : format())}
					/>
				</div>
			{:else if studio.currentView === "flow"}
				<div class="pane"><Flow {session} /></div>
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
					{:else if studio.mode === "emoji-pack"}
						<EmojiPackBuilder pack={studio.emojiPack} />
					{/if}
				</div>
			{/if}
		</Panel>
		<div
			class="splitter splitter-vertical"
			role="separator"
			aria-orientation="vertical"
			aria-label="Resize editor"
			title="Drag to resize, double-click to reset"
			ondblclick={() => layout.resetEditor()}
			{@attach editorDrag}
		></div>
		<section class="device" class:collapsed={layout.deviceHidden}>
			{#if layout.deviceHidden}
				<button class="sidebar-icon device-toggle" type="button" title="Show phone (⌘⌥B)" aria-label="Show phone" aria-expanded="false" onclick={() => layout.toggleDevice()}>«</button>
				<span class="device-rail-label">Phone</span>
			{:else}
				<div class="device-head">
					<Segmented
						label="Screen"
						size="small"
						items={studio.mode === "icon-pack" ? [...SCREENS, { value: "icons", label: "Icons" }] : SCREENS}
						value={session.route.split("/")[0]}
						select={(route) => session.navigate(route)}
					/>
					<button class="sidebar-icon device-toggle" type="button" title="Hide phone (⌘⌥B)" aria-label="Hide phone" aria-expanded="true" onclick={() => layout.toggleDevice()}>»</button>
				</div>
			{/if}
			<div class="device-body" hidden={layout.deviceHidden}>
				<Phone {session} {studio} />
				<p class="hint">{HINTS[studio.mode]}</p>
			</div>
		</section>
	</div>
	{#if layout.panelClosed}
		<button class="panel-reopen glass-button small" type="button" title="Show the panel (⌘J)" onclick={() => layout.showPanel()}>Show panel</button>
	{:else}
		<div class="splitter splitter-horizontal" role="separator" aria-orientation="horizontal" aria-label="Resize panel" {@attach panelDrag}></div>
		<Console {session} hidden={layout.panelHidden} toggle={() => layout.togglePanel()} close={() => layout.closePanel()} reveal={(line) => editor?.reveal(line)} />
	{/if}
</main>

<Dialogs dialogs={workspace.dialogs} />
