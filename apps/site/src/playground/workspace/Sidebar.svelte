<script lang="ts">
	import Panel from "../../ui/Panel.svelte";
	import RowMenu from "./RowMenu.svelte";
	import type { Workspace } from "./workspace.svelte.ts";

	let { workspace }: { workspace: Workspace } = $props();

	let picker = $state<HTMLInputElement>();
	let dropping = $state(false);

	const collections = $derived(workspace.collections);
	const cloud = $derived(workspace.cloud);
	const statusText = $derived.by(() => {
		const status = cloud.status;
		if (status.kind === "syncing") return "Saving online…";
		if (status.kind === "failed") return status.message;
		if (status.kind === "synced") return `Saved online at ${new Date(status.at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
		return "Saved online";
	});
	const open = $derived(collections.open);

	function importPicked(event: Event & { currentTarget: HTMLInputElement }) {
		const files = [...(event.currentTarget.files ?? [])];
		event.currentTarget.value = "";
		void workspace.importFiles(files);
	}

	function drop(event: DragEvent) {
		event.preventDefault();
		dropping = false;
		void workspace.importFiles([...(event.dataTransfer?.files ?? [])]);
	}

	function dragOver(event: DragEvent) {
		if (!event.dataTransfer?.types.includes("Files")) return;
		event.preventDefault();
		dropping = true;
	}
</script>

<Panel class="sidebar {dropping ? 'dropping' : ''} {workspace.sidebar ? '' : 'collapsed'}">
	<input bind:this={picker} type="file" accept=".zip,.lua" multiple hidden onchange={importPicked} />
	{#if !workspace.sidebar}
		<div class="sidebar-rail" role="region" aria-label="Collections" ondragover={dragOver} ondragleave={() => (dropping = false)} ondrop={drop}>
			<button class="sidebar-icon" title="Show collections (⌘B)" aria-label="Show collections" aria-expanded="false" onclick={() => workspace.toggleSidebar()}>»</button>
			<button class="sidebar-icon" title="Save (⌘S)" aria-label="Save" onclick={() => workspace.save()}>
				<span class="rail-file">{workspace.title.slice(0, 1).toUpperCase()}</span>
				{#if workspace.dirty}<span class="dirty-dot rail-dot"></span>{/if}
			</button>
			<button class="sidebar-icon" title="New collection" aria-label="New collection" onclick={() => workspace.newCollection()}>+</button>
			<button class="sidebar-icon" title="Import a collection or plugin" aria-label="Import" onclick={() => picker?.click()}>⤓</button>
		</div>
	{:else}
	<div class="sidebar-body" role="region" aria-label="Collections" ondragover={dragOver} ondragleave={() => (dropping = false)} ondrop={drop}>
		<header class="sidebar-header">
			<span>Collections</span>
			<button class="sidebar-icon" title="Import a collection or plugin" aria-label="Import" onclick={() => picker?.click()}>⤓</button>
			<button class="sidebar-icon" title="New collection" aria-label="New collection" onclick={() => workspace.newCollection()}>+</button>
			<button class="sidebar-icon" title="Collapse (⌘B)" aria-label="Collapse collections" aria-expanded="true" onclick={() => workspace.toggleSidebar()}>«</button>
		</header>
		{#if !open}
			<div class="sidebar-draft">
				<span class="sidebar-draft-name">{workspace.title}{#if workspace.dirty}<span class="dirty-dot" title="Unsaved changes"></span>{/if}</span>
				<button class="sidebar-link" onclick={() => workspace.saveAs()}>Save to a collection</button>
			</div>
		{/if}
		<ul class="tree">
			{#each collections.collections as collection (collection.id)}
				<li>
					<div class="tree-row collection-row">
						<button class="tree-toggle" aria-expanded={collection.expanded} onclick={() => collections.toggle(collection.id)}>
							<span class="tree-chevron">{collection.expanded ? "▾" : "▸"}</span>
							<span class="tree-name">{collection.name}</span>
							<span class="tree-count">{collection.plugins.length}</span>
						</button>
						<RowMenu
							label="Collection actions"
							actions={[
								{ label: "New plugin", run: () => workspace.newPlugin(collection.id) },
								{ label: "Rename", run: () => workspace.renameCollection(collection.id) },
								{ label: "Export as zip", run: () => workspace.exportCollection(collection.id) },
								{ label: "Delete", run: () => workspace.removeCollection(collection.id), danger: true },
							]}
						/>
					</div>
					{#if collection.expanded}
						<ul>
							{#each collection.plugins as plugin (plugin.id)}
								{@const target = { collection: collection.id, plugin: plugin.id }}
								{@const active = open?.plugin === plugin.id}
								<li>
									<div class="tree-row plugin-row" class:active>
										<button class="tree-open" onclick={() => workspace.openPlugin(target)}>
											<span class="tree-name">{plugin.name}</span>
											{#if active && workspace.dirty}<span class="dirty-dot" title="Unsaved changes"></span>{/if}
										</button>
										<RowMenu
											label="Plugin actions"
											actions={[
												{ label: "Rename", run: () => workspace.renamePlugin(target) },
												{ label: "Duplicate", run: () => workspace.duplicatePlugin(target) },
												{ label: "Delete", run: () => workspace.removePlugin(target), danger: true },
											]}
										/>
									</div>
								</li>
							{:else}
								<li class="tree-empty"><button class="sidebar-link" onclick={() => workspace.newPlugin(collection.id)}>New plugin</button></li>
							{/each}
						</ul>
					{/if}
				</li>
			{/each}
		</ul>
		<footer class="sidebar-account">
			{#if cloud.account}
				<div class="account-row">
					{#if cloud.account.image}<img class="account-avatar" src={cloud.account.image} alt="" />{/if}
					<span class="account-name">{cloud.account.name}</span>
					<RowMenu
						label="Account actions"
						actions={[
							{ label: "Sync now", run: () => cloud.sync() },
							{ label: "Sign out", run: () => workspace.signOut() },
							{ label: "Delete online copy", run: () => workspace.deleteOnline(), danger: true },
						]}
					/>
				</div>
				<p class="account-status" class:failed={cloud.status.kind === "failed"}>{statusText}</p>
			{:else}
				<button class="glass-button small account-sign-in" onclick={() => workspace.signIn()}>Sign in with Discord</button>
				<p class="sidebar-note">Saved in this browser. Sign in to keep your collections on every device, or export one to share it.</p>
			{/if}
		</footer>
	</div>
	{/if}
</Panel>
