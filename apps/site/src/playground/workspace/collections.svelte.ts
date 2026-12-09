import type { Positions } from "../flow/scene.ts";

const STORAGE_KEY = "astral.playground.collections";

export type SavedPlugin = { id: string; name: string; source: string; positions?: Positions; updated: number };
export type Collection = { id: string; name: string; plugins: SavedPlugin[]; expanded: boolean; updated: number };
export type OpenPlugin = { collection: string; plugin: string };

type Stored = { collections: Collection[]; open: OpenPlugin | null; deleted?: Record<string, number> };
export type CloudState = { collections: Collection[]; deleted: Record<string, number> };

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
	deleted = $state<Record<string, number>>({});
	changes = $state(0);

	constructor() {
		const stored = readStored();
		this.collections = (stored?.collections ?? [{ id: newId(), name: "My plugins", plugins: [], expanded: true, updated: Date.now() }]).map((collection) => ({ ...collection, updated: collection.updated ?? 0 }));
		this.deleted = stored?.deleted ?? {};
		this.open = stored?.open && this.find(stored.open) ? stored.open : null;
	}

	persist() {
		this.changes += 1;
		this.store();
	}

	private store() {
		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify({ collections: this.collections, open: this.open, deleted: this.deleted }));
		} catch {
			return;
		}
	}

	cloudState(): CloudState {
		return $state.snapshot({ collections: this.collections, deleted: this.deleted });
	}

	adopt(state: CloudState) {
		const expanded = new Map(this.collections.map((collection) => [collection.id, collection.expanded]));
		this.collections = state.collections.map((collection) => ({ ...collection, expanded: expanded.get(collection.id) ?? collection.expanded ?? true }));
		this.deleted = state.deleted;
		if (this.open && !this.find(this.open)) this.open = null;
		this.store();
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
		const collection: Collection = { id: newId(), name: uniqueName(name, this.collections.map((entry) => entry.name)), plugins: [], expanded: true, updated: Date.now() };
		this.collections.push(collection);
		this.persist();
		return collection;
	}

	renameCollection(id: string, name: string) {
		const collection = this.collection(id);
		if (!collection) return;
		collection.name = name;
		collection.updated = Date.now();
		this.persist();
	}

	removeCollection(id: string) {
		const removed = this.collection(id);
		for (const plugin of removed?.plugins ?? []) this.deleted[plugin.id] = Date.now();
		this.deleted[id] = Date.now();
		this.collections = this.collections.filter((collection) => collection.id !== id);
		if (this.open?.collection === id) this.open = null;
		this.persist();
	}

	toggle(id: string) {
		const collection = this.collection(id);
		if (!collection) return;
		collection.expanded = !collection.expanded;
		this.store();
	}

	addPlugin(collectionId: string, name: string, source: string, positions: Positions = {}): SavedPlugin | undefined {
		const collection = this.collection(collectionId);
		if (!collection) return undefined;
		const plugin: SavedPlugin = { id: newId(), name: uniqueName(name, collection.plugins.map((entry) => entry.name)), source, positions, updated: Date.now() };
		collection.plugins.push(plugin);
		collection.expanded = true;
		collection.updated = Date.now();
		this.persist();
		return plugin;
	}

	save(open: OpenPlugin, source: string, positions: Positions = {}) {
		const plugin = this.find(open);
		if (!plugin) return;
		plugin.source = source;
		plugin.positions = positions;
		plugin.updated = Date.now();
		this.persist();
	}

	renamePlugin(open: OpenPlugin, name: string) {
		const plugin = this.find(open);
		if (!plugin) return;
		plugin.name = name;
		plugin.updated = Date.now();
		this.persist();
	}

	duplicatePlugin(open: OpenPlugin): SavedPlugin | undefined {
		const plugin = this.find(open);
		return plugin ? this.addPlugin(open.collection, `${plugin.name} copy`, plugin.source, plugin.positions) : undefined;
	}

	removePlugin(open: OpenPlugin) {
		const collection = this.collection(open.collection);
		if (!collection) return;
		this.deleted[open.plugin] = Date.now();
		collection.plugins = collection.plugins.filter((plugin) => plugin.id !== open.plugin);
		if (this.open?.plugin === open.plugin) this.open = null;
		this.persist();
	}

	importCollection(name: string, plugins: { name: string; source: string; positions?: Positions }[]): Collection {
		const collection = this.createCollection(name);
		for (const plugin of plugins) this.addPlugin(collection.id, plugin.name, plugin.source, plugin.positions);
		return collection;
	}

	select(open: OpenPlugin | null) {
		this.open = open;
		this.store();
	}
}
