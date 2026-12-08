import { EMPTY_LAYOUT, type Layout } from "../blueprint/engine.ts";

const STORAGE_KEY = "astral.playground.collections";

export type SavedPlugin = { id: string; name: string; source: string; layout: Layout; updated: number };
export type Collection = { id: string; name: string; plugins: SavedPlugin[]; expanded: boolean };
export type OpenPlugin = { collection: string; plugin: string };

type Stored = { collections: Collection[]; open: OpenPlugin | null };

function newId(): string {
	return crypto.randomUUID();
}

function readStored(): Stored | undefined {
	try {
		const text = localStorage.getItem(STORAGE_KEY);
		return text ? (JSON.parse(text) as Stored) : undefined;
	} catch {
		return undefined;
	}
}

function uniqueName(name: string, taken: string[]): string {
	if (!taken.includes(name)) return name;
	let index = 2;
	while (taken.includes(`${name} ${index}`)) index += 1;
	return `${name} ${index}`;
}

export class Collections {
	collections = $state<Collection[]>([]);
	open = $state<OpenPlugin | null>(null);

	constructor() {
		const stored = readStored();
		this.collections = stored?.collections ?? [{ id: newId(), name: "My plugins", plugins: [], expanded: true }];
		this.open = stored?.open && this.find(stored.open) ? stored.open : null;
	}

	persist() {
		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify({ collections: this.collections, open: this.open }));
		} catch {
			return;
		}
	}

	collection(id: string): Collection | undefined {
		return this.collections.find((collection) => collection.id === id);
	}

	find(open: OpenPlugin): SavedPlugin | undefined {
		return this.collection(open.collection)?.plugins.find((plugin) => plugin.id === open.plugin);
	}

	get current(): SavedPlugin | undefined {
		return this.open ? this.find(this.open) : undefined;
	}

	get currentCollection(): Collection | undefined {
		return this.open ? this.collection(this.open.collection) : undefined;
	}

	createCollection(name: string): Collection {
		const collection: Collection = { id: newId(), name: uniqueName(name, this.collections.map((entry) => entry.name)), plugins: [], expanded: true };
		this.collections.push(collection);
		this.persist();
		return collection;
	}

	renameCollection(id: string, name: string) {
		const collection = this.collection(id);
		if (!collection) return;
		collection.name = name;
		this.persist();
	}

	removeCollection(id: string) {
		this.collections = this.collections.filter((collection) => collection.id !== id);
		if (this.open?.collection === id) this.open = null;
		this.persist();
	}

	toggle(id: string) {
		const collection = this.collection(id);
		if (!collection) return;
		collection.expanded = !collection.expanded;
		this.persist();
	}

	addPlugin(collectionId: string, name: string, source: string, layout: Layout = EMPTY_LAYOUT): SavedPlugin | undefined {
		const collection = this.collection(collectionId);
		if (!collection) return undefined;
		const plugin: SavedPlugin = { id: newId(), name: uniqueName(name, collection.plugins.map((entry) => entry.name)), source, layout, updated: Date.now() };
		collection.plugins.push(plugin);
		collection.expanded = true;
		this.persist();
		return plugin;
	}

	save(open: OpenPlugin, source: string, layout: Layout) {
		const plugin = this.find(open);
		if (!plugin) return;
		plugin.source = source;
		plugin.layout = layout;
		plugin.updated = Date.now();
		this.persist();
	}

	renamePlugin(open: OpenPlugin, name: string) {
		const plugin = this.find(open);
		if (!plugin) return;
		plugin.name = name;
		this.persist();
	}

	duplicatePlugin(open: OpenPlugin): SavedPlugin | undefined {
		const plugin = this.find(open);
		return plugin ? this.addPlugin(open.collection, `${plugin.name} copy`, plugin.source, plugin.layout) : undefined;
	}

	removePlugin(open: OpenPlugin) {
		const collection = this.collection(open.collection);
		if (!collection) return;
		collection.plugins = collection.plugins.filter((plugin) => plugin.id !== open.plugin);
		if (this.open?.plugin === open.plugin) this.open = null;
		this.persist();
	}

	importCollection(name: string, plugins: { name: string; source: string; layout?: Layout }[]): Collection {
		const collection = this.createCollection(name);
		for (const plugin of plugins) this.addPlugin(collection.id, plugin.name, plugin.source, plugin.layout);
		return collection;
	}

	select(open: OpenPlugin | null) {
		this.open = open;
		this.persist();
	}
}
