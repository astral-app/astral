import { createSignal, flush } from 'solid-js';

import { eraseDisk } from '~/playground/engine/phone-disk';
import { neededApi } from '~/playground/engine/tools';
import { download, slug } from '~/playground/export';
import type { Session } from '~/playground/session';
import { examples } from '~/playground/examples';
import { readShared } from '~/playground/share';
import { readRemix, type Remix } from './remix';

import { collectionArchive, readCollection } from './archive';
import { Collections, type OpenPlugin } from './collections';
import { Dialogs } from './dialog-state';
import { History } from './history';
import { Cloud } from './cloud';

const BLANK_PLUGIN = `astral.toasts.success("Hello", { content = "My plugin is running." })\n`;
const SIDEBAR_KEY = 'astral.playground.sidebar';
const DEFAULT_COLLECTION = 'My plugins';
const AUTOSAVE_MS = 500;

export type Baseline = { title: string; source: string };

/** Whether the sidebar was left open, defaulting to open. */
function readSidebar(): boolean {
	try {
		return localStorage.getItem(SIDEBAR_KEY) !== 'hidden';
	} catch {
		return true;
	}
}

/** The error message of anything thrown. */
// UNKNOWN: a catch clause can receive any value.
function messageOf(failure: unknown): string {
	return failure instanceof Error ? failure.message : String(failure);
}

/** The saved plugins around the editor: which one is open, saving every edit to it, and every file action. */
export class Workspace {
	readonly collections = new Collections();
	readonly dialogs = new Dialogs();
	readonly cloud = new Cloud(this.collections);
	readonly history = new History();
	private readonly sidebarSignal = createSignal(readSidebar());
	private readonly baselineSignal = createSignal<Baseline | null>(null);
	private pendingSave?: ReturnType<typeof setTimeout>;

	constructor(private session: Session) {}

	/** @returns True while the sidebar shows the collections, false while it's a rail. */
	get sidebar(): boolean {
		return this.sidebarSignal[0]();
	}

	set sidebar(value: boolean) {
		this.sidebarSignal[1](value);
		flush();
	}

	/** @returns The draft's title and the code it started from, until its first edit saves it. */
	get baseline(): Baseline | null {
		return this.baselineSignal[0]();
	}

	set baseline(value: Baseline | null) {
		this.baselineSignal[1](() => value);
		flush();
	}

	/** @returns True when the editor has edits not saved yet. */
	get dirty(): boolean {
		const current = this.collections.current;

		if (current) {
			return (
				this.session.source !== current.source ||
				JSON.stringify(this.session.flowPositions) !==
					JSON.stringify(current.positions ?? {})
			);
		}

		return this.baseline !== null && this.session.source !== this.baseline.source;
	}

	/** @returns The open plugin's name, or the draft's. */
	get title(): string {
		return this.collections.current?.name ?? this.baseline?.title ?? 'Untitled';
	}

	/** Opens a shared link or the last saved plugin, saves on leaving, and starts sync. */
	async start() {
		addEventListener('pagehide', () => this.saveNow());
		addEventListener('blur', () => this.saveNow());
		await Promise.all([this.collections.load(), this.history.load()]);
		void this.cloud.start();

		const shared = await readShared();
		const remix = await readRemix();
		const current = this.collections.current;

		if (remix) {
			this.remix(remix);
		} else if (shared) {
			this.collections.select(null);
			flush();
			this.session.open(shared.source, shared.positions);
			this.baseline = { title: shared.title || 'Shared plugin', source: shared.source };
		} else if (current) {
			this.session.open(current.source, current.positions, current.authors, current.id);
		} else {
			this.collections.select(null);
			flush();
			this.baseline = { title: Object.keys(examples)[0], source: this.session.source };
		}
	}

	/** Saves, then goes to the Discord sign-in. */
	signIn() {
		this.saveNow();

		const url = this.cloud.signInUrl();

		this.baseline = null;
		this.collections.select(this.collections.open);
		location.assign(url);
	}

	/** Signs out of the astral account. */
	async signOut() {
		await this.cloud.signOut();
	}

	/** Deletes the account's copy after asking, then signs out. */
	async deleteOnline() {
		const confirmed = await this.dialogs.confirm(
			'Delete your online copy?',
			'Collections in this browser stay.',
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		try {
			await this.cloud.deleteOnline();
			await this.cloud.signOut();
		} catch (failure) {
			await this.dialogs.notify("Couldn't delete the online copy", messageOf(failure));
		}
	}

	/** Shows or hides the collections and remembers the choice. */
	toggleSidebar() {
		this.sidebar = !this.sidebar;

		try {
			localStorage.setItem(SIDEBAR_KEY, this.sidebar ? 'shown' : 'hidden');
		} catch {
			return;
		}
	}

	/** Saves the editor shortly after the last edit, so typing doesn't write on every key. */
	autosave() {
		clearTimeout(this.pendingSave);
		this.pendingSave = setTimeout(() => this.saveNow(), AUTOSAVE_MS);
	}

	/** Saves any edits now: into the open plugin, or a draft into the default collection as a new plugin. */
	saveNow() {
		clearTimeout(this.pendingSave);

		if (!this.dirty) {
			return;
		}

		const open = this.collections.open;

		if (open) {
			this.collections.save(open, this.session.source, this.session.flowPositions);
			this.history.record(open.plugin, this.session.source);
		} else {
			this.saveDraft(this.title);
		}
	}

	/** Adds the draft to the default collection, making it if it's gone, and opens it there. */
	private saveDraft(name: string) {
		const home =
			this.collections.collections.find((entry) => entry.name === DEFAULT_COLLECTION) ??
			this.collections.createCollection(DEFAULT_COLLECTION);
		const plugin = this.collections.addPlugin(
			home.id,
			name,
			this.session.source,
			this.session.flowPositions,
		);

		if (!plugin) {
			return;
		}

		this.collections.select({ collection: home.id, plugin: plugin.id });
		this.baseline = null;
		this.session.keepAs(plugin.id);
	}

	/**
	 * Opens a saved plugin in the editor.
	 * @param open Where the plugin lives.
	 */
	openPlugin(open: OpenPlugin) {
		if (this.collections.open?.plugin === open.plugin) {
			return;
		}

		this.saveNow();

		const plugin = this.collections.find(open);

		if (!plugin) {
			return;
		}

		this.collections.select(open);
		this.baseline = null;
		this.session.open(plugin.source, plugin.positions, plugin.authors, plugin.id);
	}

	/**
	 * Loads an example as a draft; its first edit saves it.
	 * @param name The example's name.
	 */
	/**
	 * Puts an earlier version back into the open plugin, keeping the current one as a version first.
	 * @param source The version's source.
	 */
	restoreVersion(source: string) {
		const open = this.collections.open;

		if (!open) {
			return;
		}

		this.history.record(open.plugin, this.session.source, true);
		this.session.open(source, this.session.flowPositions, this.session.authors, open.plugin);
		this.collections.save(open, source, this.session.flowPositions);
		this.history.record(open.plugin, source, true);
	}

	openExample(name: string) {
		this.saveNow();
		this.collections.select(null);
		this.session.loadExample(name);
		flush();
		this.baseline = { title: name, source: this.session.source };
	}

	/**
	 * Copies a marketplace plugin into the default collection as a new project, keeping its authors, and opens it.
	 * @param remix The plugin's name, authors and code.
	 */
	remix(remix: Remix) {
		this.saveNow();

		const home =
			this.collections.collections.find((entry) => entry.name === DEFAULT_COLLECTION) ??
			this.collections.createCollection(DEFAULT_COLLECTION);
		const plugin = this.collections.addPlugin(
			home.id,
			remix.name,
			remix.source,
			{},
			remix.authors,
		);

		if (!plugin) {
			return;
		}

		this.collections.select({ collection: home.id, plugin: plugin.id });
		this.baseline = null;
		this.session.open(plugin.source, plugin.positions, plugin.authors, plugin.id);
	}

	/**
	 * Adds a starter plugin to a collection and opens it.
	 * @param collection The collection's id.
	 */
	async newPlugin(collection: string) {
		const answer = await this.dialogs.askName({
			title: 'New plugin',
			confirm: 'Create',
			value: 'My plugin',
		});

		if (!answer) {
			return;
		}

		this.saveNow();

		const plugin = this.collections.addPlugin(collection, answer.name, BLANK_PLUGIN);

		if (!plugin) {
			return;
		}

		this.collections.select({ collection, plugin: plugin.id });
		this.baseline = null;
		this.session.open(plugin.source, plugin.positions, plugin.authors, plugin.id);
	}

	/** Asks for a name and adds an empty collection. */
	async newCollection() {
		const answer = await this.dialogs.askName({
			title: 'New collection',
			confirm: 'Create',
			value: 'New collection',
		});

		if (answer) {
			this.collections.createCollection(answer.name);
		}
	}

	/**
	 * Asks for a collection's new name.
	 * @param id The collection's id.
	 */
	async renameCollection(id: string) {
		const collection = this.collections.collection(id);

		if (!collection) {
			return;
		}

		const answer = await this.dialogs.askName({
			title: 'Rename collection',
			confirm: 'Rename',
			value: collection.name,
		});

		if (answer) {
			this.collections.renameCollection(id, answer.name);
		}
	}

	/**
	 * Deletes a collection after asking; an open plugin in it stays in the editor as a draft.
	 * @param id The collection's id.
	 */
	async removeCollection(id: string) {
		const collection = this.collections.collection(id);

		if (!collection) {
			return;
		}

		const count = collection.plugins.length;
		const confirmed = await this.dialogs.confirm(
			`Delete ${collection.name}?`,
			`Its ${count === 1 ? 'plugin goes' : `${count} plugins go`} too. Export it first to keep a copy.`,
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		const wasOpen = this.collections.open?.collection === id;
		const title = this.title;

		this.collections.removeCollection(id);

		if (wasOpen) {
			this.baseline = { title, source: this.session.source };
		}
	}

	/**
	 * Asks for a plugin's new name.
	 * @param open Where the plugin lives.
	 */
	async renamePlugin(open: OpenPlugin) {
		const plugin = this.collections.find(open);

		if (!plugin) {
			return;
		}

		const answer = await this.dialogs.askName({
			title: 'Rename plugin',
			confirm: 'Rename',
			value: plugin.name,
		});

		if (answer) {
			this.collections.renamePlugin(open, answer.name);
		}
	}

	/**
	 * Names the plugin in the editor: renames the saved plugin, or saves the draft under the name.
	 * @param name The new name; blank keeps the old one.
	 */
	rename(name: string) {
		const trimmed = name.trim();
		const open = this.collections.open;

		if (!trimmed) {
			return;
		}

		if (open) {
			this.collections.renamePlugin(open, trimmed);
		} else {
			this.saveDraft(trimmed);
		}
	}

	/**
	 * Copies a plugin into its collection.
	 * @param open Where the plugin lives.
	 */
	duplicatePlugin(open: OpenPlugin) {
		this.collections.duplicatePlugin(open);
	}

	/**
	 * Deletes a plugin after asking; if it was open, it stays in the editor as a draft.
	 * @param open Where the plugin lives.
	 */
	async removePlugin(open: OpenPlugin) {
		const plugin = this.collections.find(open);

		if (!plugin) {
			return;
		}

		const confirmed = await this.dialogs.confirm(
			`Delete ${plugin.name}?`,
			"This can't be undone.",
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		const wasOpen = this.collections.open?.plugin === open.plugin;
		const name = plugin.name;

		this.collections.removePlugin(open);
		this.history.forget(open.plugin);
		void eraseDisk(open.plugin).catch(() => undefined);

		if (wasOpen) {
			this.baseline = { title: name, source: this.session.source };
		}
	}

	/**
	 * Downloads a collection as a zip, saving the open plugin's latest edits first.
	 * @param id The collection's id.
	 */
	exportCollection(id: string) {
		if (!this.collections.collection(id)) {
			return;
		}

		if (this.collections.open?.collection === id) {
			this.saveNow();
		}

		const collection = this.collections.collection(id);

		if (!collection) {
			return;
		}

		const archive = collectionArchive(collection, neededApi, (source) =>
			this.session.permissionsOf(source),
		);

		download(archive, `${slug(collection.name)}.zip`);
	}

	/**
	 * Imports each file as a collection, telling the user about any that fail.
	 * @param files Zip archives or `.lua` files.
	 */
	async importFiles(files: File[]) {
		for (const file of files) {
			try {
				const imported = await readCollection(file);

				this.collections.importCollection(imported.name, imported.plugins);
			} catch (failure) {
				await this.dialogs.notify(`Couldn't import ${file.name}`, messageOf(failure));
			}
		}
	}
}
