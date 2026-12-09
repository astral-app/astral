import { EMPTY_LAYOUT, type Layout } from "../blueprint/engine.ts";
import { download, slug } from "../export.ts";
import { examples } from "../examples.ts";
import type { Session } from "../session.svelte.ts";
import { readShared } from "../share.ts";
import { collectionArchive, readCollection } from "./archive.ts";
import { Cloud } from "./cloud.svelte.ts";
import { Collections, type OpenPlugin } from "./collections.svelte.ts";
import { Dialogs } from "./dialogs.svelte.ts";

const BLANK_PLUGIN = `astral.toasts.success("Hello", { content = "My plugin is running." })\n`;
const SIDEBAR_KEY = "astral.playground.sidebar";

function sameLayout(left: Layout, right: Layout): boolean {
	return JSON.stringify(left.positions) === JSON.stringify(right.positions);
}

function readSidebar(): boolean {
	try {
		return localStorage.getItem(SIDEBAR_KEY) !== "hidden";
	} catch {
		return true;
	}
}

export class Workspace {
	readonly collections = new Collections();
	readonly dialogs = new Dialogs();
	readonly cloud = new Cloud(this.collections);
	sidebar = $state(readSidebar());
	baseline = $state<{ title: string; source: string } | null>(null);

	constructor(private session: Session) {}

	get dirty(): boolean {
		const current = this.collections.current;
		if (current) return this.session.source !== current.source || !sameLayout(this.session.layout, current.layout);
		return this.baseline !== null && this.session.source !== this.baseline.source;
	}

	get title(): string {
		return this.collections.current?.name ?? this.baseline?.title ?? "Untitled";
	}

	async start() {
		addEventListener("beforeunload", (event) => {
			if (this.dirty) event.preventDefault();
		});
		void this.cloud.start();
		const shared = await readShared();
		const current = this.collections.current;
		if (shared) {
			this.collections.select(null);
			this.session.open(shared.source, shared.layout ?? EMPTY_LAYOUT);
			this.baseline = { title: shared.title || "Shared plugin", source: shared.source };
		} else if (current) this.session.open(current.source, current.layout);
		else {
			this.collections.select(null);
			this.baseline = { title: Object.keys(examples)[0], source: this.session.source };
		}
	}

	async signIn() {
		if (!(await this.guard())) return;
		const url = this.cloud.signInUrl();
		this.baseline = null;
		this.collections.select(this.collections.open);
		location.assign(url);
	}

	async signOut() {
		await this.cloud.signOut();
	}

	async deleteOnline() {
		const confirmed = await this.dialogs.confirm("Delete your online copy?", "This deletes the collections saved to your astral account. The ones in this browser stay.", "Delete");
		if (!confirmed) return;
		try {
			await this.cloud.deleteOnline();
			await this.cloud.signOut();
		} catch (failure) {
			await this.dialogs.notify("Couldn't delete the online copy", failure instanceof Error ? failure.message : String(failure));
		}
	}

	toggleSidebar() {
		this.sidebar = !this.sidebar;
		try {
			localStorage.setItem(SIDEBAR_KEY, this.sidebar ? "shown" : "hidden");
		} catch {
			return;
		}
	}

	async guard(): Promise<boolean> {
		if (!this.dirty) return true;
		const choice = await this.dialogs.askUnsaved(this.title);
		if (choice === "cancel") return false;
		if (choice === "discard") return true;
		return this.save();
	}

	async save(): Promise<boolean> {
		const open = this.collections.open;
		if (!open) return this.saveAs();
		this.collections.save(open, this.session.source, $state.snapshot(this.session.layout));
		return true;
	}

	async saveAs(): Promise<boolean> {
		const options = this.collections.collections.map(({ id, name }) => ({ id, name }));
		if (options.length === 0) options.push({ id: this.collections.createCollection("My plugins").id, name: "My plugins" });
		const answer = await this.dialogs.askName({ title: "Save plugin", confirm: "Save", value: this.title, collections: options, collection: this.collections.open?.collection });
		if (!answer) return false;
		const plugin = this.collections.addPlugin(answer.collection, answer.name, this.session.source, $state.snapshot(this.session.layout));
		if (!plugin) return false;
		this.collections.select({ collection: answer.collection, plugin: plugin.id });
		this.baseline = null;
		return true;
	}

	async openPlugin(open: OpenPlugin) {
		if (this.collections.open?.plugin === open.plugin || !(await this.guard())) return;
		const plugin = this.collections.find(open);
		if (!plugin) return;
		this.collections.select(open);
		this.baseline = null;
		this.session.open(plugin.source, plugin.layout);
	}

	async openExample(name: string) {
		if (!(await this.guard())) return;
		this.collections.select(null);
		this.session.loadExample(name);
		this.baseline = { title: name, source: this.session.source };
	}

	async newPlugin(collection: string) {
		const answer = await this.dialogs.askName({ title: "New plugin", confirm: "Create", value: "My plugin" });
		if (!answer || !(await this.guard())) return;
		const plugin = this.collections.addPlugin(collection, answer.name, BLANK_PLUGIN);
		if (!plugin) return;
		this.collections.select({ collection, plugin: plugin.id });
		this.baseline = null;
		this.session.open(plugin.source, plugin.layout);
	}

	async newCollection() {
		const answer = await this.dialogs.askName({ title: "New collection", confirm: "Create", value: "New collection" });
		if (answer) this.collections.createCollection(answer.name);
	}

	async renameCollection(id: string) {
		const collection = this.collections.collection(id);
		if (!collection) return;
		const answer = await this.dialogs.askName({ title: "Rename collection", confirm: "Rename", value: collection.name });
		if (answer) this.collections.renameCollection(id, answer.name);
	}

	async removeCollection(id: string) {
		const collection = this.collections.collection(id);
		if (!collection) return;
		const count = collection.plugins.length;
		const confirmed = await this.dialogs.confirm(`Delete ${collection.name}?`, `This deletes the collection and its ${count === 1 ? "plugin" : `${count} plugins`} from this browser. Export it first to keep a copy.`, "Delete");
		if (!confirmed) return;
		const wasOpen = this.collections.open?.collection === id;
		this.collections.removeCollection(id);
		if (wasOpen) this.baseline = { title: "Unsaved plugin", source: this.session.source };
	}

	async renamePlugin(open: OpenPlugin) {
		const plugin = this.collections.find(open);
		if (!plugin) return;
		const answer = await this.dialogs.askName({ title: "Rename plugin", confirm: "Rename", value: plugin.name });
		if (answer) this.collections.renamePlugin(open, answer.name);
	}

	duplicatePlugin(open: OpenPlugin) {
		this.collections.duplicatePlugin(open);
	}

	async removePlugin(open: OpenPlugin) {
		const plugin = this.collections.find(open);
		if (!plugin) return;
		if (!(await this.dialogs.confirm(`Delete ${plugin.name}?`, "This deletes the plugin from this browser.", "Delete"))) return;
		const wasOpen = this.collections.open?.plugin === open.plugin;
		this.collections.removePlugin(open);
		if (wasOpen) this.baseline = { title: plugin.name, source: this.session.source };
	}

	exportCollection(id: string) {
		const collection = this.collections.collection(id);
		if (!collection) return;
		if (this.collections.open?.collection === id) void this.save();
		download(collectionArchive(collection, this.session.apiVersion(), (source) => this.session.permissionsOf(source)), `${slug(collection.name)}.zip`);
	}

	async importFiles(files: File[]) {
		for (const file of files) {
			try {
				const imported = await readCollection(file);
				this.collections.importCollection(imported.name, imported.plugins);
			} catch (failure) {
				await this.dialogs.notify(`Couldn't import ${file.name}`, failure instanceof Error ? failure.message : String(failure));
			}
		}
	}
}
