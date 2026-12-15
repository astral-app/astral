import { createSignal, createStore, flush, snapshot } from 'solid-js';

import type { Author } from '~/addons/types';
import type { Positions } from '~/playground/flow/scene';

import type { ImportedPlugin } from './archive';
import { readStored as readStoredText, writeStored } from './opfs-store';

const STORAGE_KEY = 'astral.playground.collections';

export type GithubLink = { repository: string; branch: string; folder: string; base?: string };
export type SavedPlugin = {
	id: string;
	name: string;
	source: string;
	positions?: Positions;
	authors?: Author[];
	github?: GithubLink;
	updated: number;
};
export type Collection = {
	id: string;
	name: string;
	plugins: SavedPlugin[];
	expanded: boolean;
	updated: number;
};
export type OpenPlugin = { collection: string; plugin: string };
export type CloudState = { collections: Collection[]; deleted: Record<string, number> };

type Stored = {
	collections: Collection[];
	open: OpenPlugin | null;
	deleted?: Record<string, number>;
};
type State = {
	collections: Collection[];
	open: OpenPlugin | null;
	deleted: Record<string, number>;
};

/** A fresh id for a collection or plugin. */
function newId(): string {
	return crypto.randomUUID();
}

function parseStored(text: string | undefined): Stored | undefined {
	try {
		return text ? (JSON.parse(text) as Stored) : undefined;
	} catch {
		return undefined;
	}
}

/** `name`, or `name 2`, `name 3`… when it's taken. */
function uniqueName(name: string, taken: string[]): string {
	if (!taken.includes(name)) {
		return name;
	}

	let index = 2;

	while (taken.includes(`${name} ${index}`)) {
		index += 1;
	}

	return `${name} ${index}`;
}

/** The collection with `id` in a state or draft. */
function collectionIn(state: State, id: string): Collection | undefined {
	return state.collections.find((collection) => collection.id === id);
}

/** The plugin `open` points at in a state or draft. */
function pluginIn(state: State, open: OpenPlugin): SavedPlugin | undefined {
	return collectionIn(state, open.collection)?.plugins.find(
		(plugin) => plugin.id === open.plugin,
	);
}

/** The first state: what this browser saved, or one empty collection. */
function initialState(stored?: Stored): State {
	const collections = (
		stored?.collections ?? [
			{ id: newId(), name: 'My plugins', plugins: [], expanded: true, updated: Date.now() },
		]
	).map((collection) => ({ ...collection, updated: collection.updated ?? 0 }));
	const state: State = { collections, open: null, deleted: stored?.deleted ?? {} };

	if (stored?.open && pluginIn(state, stored.open)) {
		state.open = stored.open;
	}

	return state;
}

/** The user's plugin collections, kept in this browser and tombstoned on delete for cloud sync. */
export class Collections {
	private state: State;
	private setState: (write: (draft: State) => void) => void;
	private readonly count = createSignal(0);

	constructor() {
		const [state, setState] = createStore(initialState());

		this.state = state;
		this.setState = setState;
	}

	/** Replaces the first empty state with what this browser saved. */
	async load() {
		const stored = parseStored(await readStoredText(STORAGE_KEY));

		if (stored) {
			const loaded = initialState(stored);

			this.update((draft) => {
				draft.collections = loaded.collections;
				draft.open = loaded.open;
				draft.deleted = loaded.deleted;
			});
		}
	}

	/** @returns Every collection, in sidebar order. */
	get collections(): Collection[] {
		return this.state.collections;
	}

	/** @returns The plugin being edited, if it's saved. */
	get open(): OpenPlugin | null {
		return this.state.open;
	}

	/** @returns When each removed collection or plugin was deleted, by id. */
	get deleted(): Record<string, number> {
		return this.state.deleted;
	}

	/** @returns A counter that ticks on every change worth syncing. */
	get changes(): number {
		return this.count[0]();
	}

	/** Writes the state now, so reads right after see it, as the Svelte original did. */
	private update(write: (draft: State) => void) {
		this.setState(write);
		flush();
	}

	/** Saves to this browser and marks a change for the cloud. */
	persist() {
		this.count[1]((value) => value + 1);
		flush();
		this.store();
	}

	/** Saves to this browser only. */
	private store() {
		writeStored(STORAGE_KEY, JSON.stringify(snapshot(this.state)));
	}

	/**
	 * The state the cloud keeps: collections and tombstones, as plain data.
	 * @returns A copy safe to send.
	 */
	cloudState(): CloudState {
		return {
			collections: structuredClone(snapshot(this.state.collections)),
			deleted: { ...snapshot(this.state.deleted) },
		};
	}

	/**
	 * Takes the cloud's merged state, keeping which collections are expanded here.
	 * @param state The merged collections and tombstones.
	 */
	adopt(state: CloudState) {
		const expanded = new Map(
			this.collections.map((collection) => [collection.id, collection.expanded]),
		);

		this.update((draft) => {
			draft.collections = state.collections.map((collection) => ({
				...collection,
				expanded: expanded.get(collection.id) ?? collection.expanded ?? true,
			}));
			draft.deleted = state.deleted;

			if (draft.open && !pluginIn(draft, draft.open)) {
				draft.open = null;
			}
		});
		this.store();
	}

	/**
	 * @param id The collection's id.
	 * @returns The collection, if it exists.
	 */
	collection(id: string): Collection | undefined {
		return collectionIn(this.state, id);
	}

	/**
	 * @param open Where the plugin lives.
	 * @returns The plugin, if it exists.
	 */
	find(open: OpenPlugin): SavedPlugin | undefined {
		return pluginIn(this.state, open);
	}

	/** @returns The saved plugin being edited. */
	get current(): SavedPlugin | undefined {
		return this.open ? this.find(this.open) : undefined;
	}

	/** @returns The collection holding the plugin being edited. */
	get currentCollection(): Collection | undefined {
		return this.open ? this.collection(this.open.collection) : undefined;
	}

	/**
	 * Adds an empty, expanded collection at the end.
	 * @param name The name; a number is added if it's taken.
	 * @returns The new collection.
	 */
	createCollection(name: string): Collection {
		const taken = this.collections.map((entry) => entry.name);
		const collection: Collection = {
			id: newId(),
			name: uniqueName(name, taken),
			plugins: [],
			expanded: true,
			updated: Date.now(),
		};

		this.update((draft) => {
			draft.collections.push(collection);
		});
		this.persist();

		return collection;
	}

	/**
	 * @param id The collection's id.
	 * @param name Its new name.
	 */
	renameCollection(id: string, name: string) {
		if (!this.collection(id)) {
			return;
		}

		this.update((draft) => {
			const collection = collectionIn(draft, id);

			if (!collection) {
				return;
			}

			collection.name = name;
			collection.updated = Date.now();
		});
		this.persist();
	}

	/**
	 * Deletes a collection and its plugins, leaving tombstones so the cloud deletes them too.
	 * @param id The collection's id.
	 */
	removeCollection(id: string) {
		this.update((draft) => {
			const now = Date.now();

			for (const plugin of collectionIn(draft, id)?.plugins ?? []) {
				draft.deleted[plugin.id] = now;
			}

			draft.deleted[id] = now;
			draft.collections = draft.collections.filter((collection) => collection.id !== id);

			if (draft.open?.collection === id) {
				draft.open = null;
			}
		});
		this.persist();
	}

	/**
	 * Expands or collapses a collection in the sidebar. Not synced.
	 * @param id The collection's id.
	 */
	toggle(id: string) {
		this.update((draft) => {
			const collection = collectionIn(draft, id);

			if (collection) {
				collection.expanded = !collection.expanded;
			}
		});
		this.store();
	}

	/**
	 * Adds a plugin to a collection and expands it.
	 * @param collectionId The collection's id.
	 * @param name The name; a number is added if the collection already has it.
	 * @param source The plugin's code.
	 * @param positions Where its Flow nodes were dragged.
	 * @param authors The original authors of a remixed plugin.
	 * @returns The new plugin, or nothing when the collection is gone.
	 */
	addPlugin(
		collectionId: string,
		name: string,
		source: string,
		positions: Positions = {},
		authors: Author[] = [],
	): SavedPlugin | undefined {
		const collection = this.collection(collectionId);

		if (!collection) {
			return undefined;
		}

		const plugin: SavedPlugin = {
			id: newId(),
			name: uniqueName(
				name,
				collection.plugins.map((entry) => entry.name),
			),
			source,
			positions: structuredClone(snapshot(positions)),
			...(authors.length ? { authors } : {}),
			updated: Date.now(),
		};

		this.update((draft) => {
			const target = collectionIn(draft, collectionId);

			if (!target) {
				return;
			}

			target.plugins.push(plugin);
			target.expanded = true;
			target.updated = Date.now();
		});
		this.persist();

		return plugin;
	}

	/**
	 * Writes the editor's code and Flow positions into a saved plugin.
	 * @param open Where the plugin lives.
	 * @param source Its code.
	 * @param positions Where its Flow nodes were dragged.
	 */
	save(open: OpenPlugin, source: string, positions: Positions = {}) {
		if (!this.find(open)) {
			return;
		}

		const copy = structuredClone(snapshot(positions));

		this.update((draft) => {
			const plugin = pluginIn(draft, open);

			if (!plugin) {
				return;
			}

			plugin.source = source;
			plugin.positions = copy;
			plugin.updated = Date.now();
		});
		this.persist();
	}

	/**
	 * @param open Where the plugin lives.
	 * @param name Its new name.
	 */
	renamePlugin(open: OpenPlugin, name: string) {
		if (!this.find(open)) {
			return;
		}

		this.update((draft) => {
			const plugin = pluginIn(draft, open);

			if (!plugin) {
				return;
			}

			plugin.name = name;
			plugin.updated = Date.now();
		});
		this.persist();
	}

	/**
	 * @param open Where the plugin lives.
	 * @param link The repository folder it syncs with, or nothing to unlink it.
	 */
	linkGithub(open: OpenPlugin, link: GithubLink | undefined) {
		if (!this.find(open)) {
			return;
		}

		this.update((draft) => {
			const plugin = pluginIn(draft, open);

			if (!plugin) {
				return;
			}

			plugin.github = link;
			plugin.updated = Date.now();
		});
		this.persist();
	}

	/**
	 * Copies a plugin into the same collection as `<name> copy`.
	 * @param open Where the plugin lives.
	 * @returns The copy, or nothing when the plugin is gone.
	 */
	duplicatePlugin(open: OpenPlugin): SavedPlugin | undefined {
		const plugin = this.find(open);

		return plugin
			? this.addPlugin(
					open.collection,
					`${plugin.name} copy`,
					plugin.source,
					plugin.positions,
				)
			: undefined;
	}

	/**
	 * Deletes a plugin, leaving a tombstone so the cloud deletes it too.
	 * @param open Where the plugin lives.
	 */
	removePlugin(open: OpenPlugin) {
		if (!this.collection(open.collection)) {
			return;
		}

		this.update((draft) => {
			const collection = collectionIn(draft, open.collection);

			if (!collection) {
				return;
			}

			draft.deleted[open.plugin] = Date.now();
			collection.plugins = collection.plugins.filter((plugin) => plugin.id !== open.plugin);

			if (draft.open?.plugin === open.plugin) {
				draft.open = null;
			}
		});
		this.persist();
	}

	/**
	 * Adds an imported collection with its plugins.
	 * @param name The collection's name; a number is added if it's taken.
	 * @param plugins The plugins to add.
	 * @returns The new collection.
	 */
	importCollection(name: string, plugins: ImportedPlugin[]): Collection {
		const collection = this.createCollection(name);

		for (const plugin of plugins) {
			this.addPlugin(
				collection.id,
				plugin.name,
				plugin.source,
				plugin.positions,
				plugin.authors,
			);
		}

		return collection;
	}

	/**
	 * Marks which saved plugin the editor shows, or none for an unsaved draft.
	 * @param open Where the plugin lives, or null.
	 */
	select(open: OpenPlugin | null) {
		this.update((draft) => {
			draft.open = open;
		});
		this.store();
	}
}
