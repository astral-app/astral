import { createSignal, flush } from 'solid-js';

import type { AddonKind, Author } from '~/addons/types';
import { eraseDisk } from '~/studio/engine/phone-disk';
import { manifestProblems, parseToml } from '~/studio/engine/tools';
import { download, slug, zip } from '~/studio/export';
import { examples } from '~/studio/examples';
import { lessonNamed } from '~/studio/lessons/lessons';
import { fetchText, type Session } from '~/studio/session';
import { phoneLink, readShared, sharedDisk, sharedLink, type Shared } from '~/studio/share';
import { edit } from '~/studio/builders/editable';
import { VISUAL_KINDS, type Studio, type VisualKind } from '~/studio/studio';

import {
	buildAddon,
	renamedSource,
	type AddonContent,
	type BuildOptions,
	type BuiltAddon,
} from './addon-files';
import { projectArchive, readImport, type ImportedAddon, type PackedAddon } from './archive';
import { Cloud } from './cloud';
import { Dialogs } from './dialog-state';
import { History } from './history';
import { erasePackFiles, readPackFiles, writePackFiles } from './pack-store';
import { listing, MAIN_FILE, pathProblem, pluginFiles, type PluginFiles } from './plugin-files';
import { kindOf, Projects, type NewAddon, type OpenAddon, type SavedAddon } from './projects';
import { loadRemix, takeRemixId } from './remix';

const BLANK_PLUGIN = `astral.toasts.success("Hello", { content = "My plugin is running." })\n`;
const SIDEBAR_KEY = 'astral.playground.sidebar';
const OLD_THEME_KEY = 'astral.playground.theme';
const SIDEBAR_MIN_WIDTH = 1180;
const AUTOSAVE_MS = 500;

export type NewAddonAnswer = {
	kind: AddonKind;
	name: string;
	project: string;
	start?: string;
	remix?: string;
};
export type NewAddonRequest = { kind?: AddonKind; project?: string; start?: string };

function readSidebar(): boolean {
	try {
		const stored = localStorage.getItem(SIDEBAR_KEY);

		return stored ? stored !== 'hidden' : innerWidth >= SIDEBAR_MIN_WIDTH;
	} catch {
		return true;
	}
}

function takeOldTheme(): string | undefined {
	try {
		const text = localStorage.getItem(OLD_THEME_KEY);

		localStorage.removeItem(OLD_THEME_KEY);

		return text ? (JSON.parse(text) as string) : undefined;
	} catch {
		return undefined;
	}
}

/** The error message of anything thrown. */
// UNKNOWN: a catch clause can receive any value.
function messageOf(failure: unknown): string {
	return failure instanceof Error ? failure.message : String(failure);
}

const THEME_DETAILS = ['id', 'name', 'version', 'description'];

function isBlankTheme(source: string): boolean {
	return Object.keys(parseToml(source)).every((key) => THEME_DETAILS.includes(key));
}

function isVisual(kind: AddonKind): kind is VisualKind {
	return kind !== 'plugin';
}

/**
 * Names the storage of an addon that an editor shows in its own panel.
 * @param title The addon's folder.
 * @returns The key.
 */
export function editorDisk(title: string): string {
	return `editor:${title}`;
}

export class Workspace {
	readonly projects = new Projects();
	readonly dialogs = new Dialogs();
	readonly cloud = new Cloud(this.projects);
	readonly history = new History();
	private readonly sidebarSignal = createSignal(readSidebar());
	private readonly draftSignal = createSignal<string | null>(null);
	private readonly creatingSignal = createSignal<NewAddonRequest | null>(null);
	private savedSignature = '';
	private savedFiles = '';
	private opening = 0;
	private ranPlugin = false;
	private pendingSave?: ReturnType<typeof setTimeout>;
	private ready = false;

	constructor(
		private session: Session,
		private studio: Studio,
		private framed = false,
	) {}

	/** @returns True while the sidebar shows the projects. */
	get sidebar(): boolean {
		return this.sidebarSignal[0]();
	}

	set sidebar(value: boolean) {
		this.sidebarSignal[1](value);
		flush();
	}

	/** @returns The title of an addon that's in no project yet; its first edit saves it. */
	get draft(): string | null {
		return this.draftSignal[0]();
	}

	set draft(value: string | null) {
		this.draftSignal[1](() => value);
		flush();
	}

	/** @returns What the New addon dialog asks for, while it's open. */
	get creating(): NewAddonRequest | null {
		return this.creatingSignal[0]();
	}

	set creating(value: NewAddonRequest | null) {
		this.creatingSignal[1](() => value);
		flush();
	}

	/** @returns What the editor holds, as text that changes with every edit. */
	get signature(): string {
		const kind = this.studio.mode;

		return isVisual(kind)
			? `${kind}:${this.studio.signature(kind)}`
			: `${kind}:${this.session.source}${JSON.stringify([this.session.files, this.session.flowPositions])}`;
	}

	/** @returns True when the editor has edits not saved yet. */
	get dirty(): boolean {
		return this.signature !== this.savedSignature;
	}

	/** @returns The open addon's name, or the draft's. */
	get title(): string {
		const kind = this.studio.mode;

		return isVisual(kind)
			? this.studio.addon(kind).name
			: (this.projects.current?.name ?? this.draft ?? 'Untitled');
	}

	/** @returns The open addon's source: every file of a plugin, TOML or a pack's manifest. */
	get source(): string {
		const { source, modules } = this.content();

		return listing(source, modules);
	}

	/** @returns The authors the open addon credits besides its user. */
	get authors(): Author[] {
		return this.content().authors ?? [];
	}

	async start() {
		addEventListener('pagehide', () => this.saveNow());
		addEventListener('blur', () => this.saveNow());
		await Promise.all([this.projects.load(), this.history.load()]);
		this.adoptOldTheme();
		void this.cloud.start();

		try {
			await this.showFirst();
		} finally {
			this.ready = true;
		}
	}

	private async showFirst() {
		const shared = await readShared();
		const remix = await this.readRemix(takeRemixId());
		const kind = this.takeRequestedKind();
		const open = this.projects.open;

		if (remix) {
			await this.add(this.projects.home().id, remix);
		} else if (shared) {
			await this.showShared(shared);
		} else if (kind && isVisual(kind)) {
			const blank = this.studio.blank(kind);

			await this.showDraft({ kind, name: '', ...blank });
		} else if (open && this.projects.current) {
			await this.show(open);
		} else {
			const [name, source] = Object.entries(examples)[0];

			await this.showDraft({ kind: 'plugin', name, source, files: [] });
		}
	}

	private takeRequestedKind(): AddonKind | undefined {
		const url = new URL(location.href);
		const mode = url.searchParams.get('mode');

		if (!mode) {
			return undefined;
		}

		url.searchParams.delete('mode');
		history.replaceState(history.state, '', url);

		return (['plugin', ...VISUAL_KINDS] as AddonKind[]).find((kind) => kind === mode);
	}

	private adoptOldTheme() {
		const source = takeOldTheme();

		if (!source || isBlankTheme(source)) {
			return;
		}

		const theme = this.projects.addAddon(this.projects.home().id, {
			kind: 'theme',
			name: this.nameIn('theme', source),
			source,
		});

		this.projects.wear('theme', theme?.id);
	}

	private nameIn(kind: VisualKind, source: string): string {
		const name = /^name\s*=\s*"([^"]*)"/m.exec(source)?.[1];

		return name || this.studio.addon(kind).name;
	}

	private async showShared(shared: Shared) {
		const name = shared.title || 'Shared addon';
		const content = {
			kind: shared.kind ?? 'plugin',
			name,
			source: shared.source,
			files: [],
			modules: shared.modules,
			positions: shared.positions,
		};

		if (this.framed) {
			await this.showDraft(content, editorDisk(name));
		} else {
			await this.showDraft(content, await sharedDisk(shared), true);
		}
	}

	private async showDraft(
		content: ImportedAddon,
		disk = `example:${content.name}`,
		fromLink = false,
	) {
		const turn = (this.opening += 1);

		this.projects.select(null);
		this.put(content, disk, fromLink);
		this.draft = content.name;
		this.markSaved();
		await this.dress(turn);
	}

	private async show(open: OpenAddon) {
		const turn = (this.opening += 1);
		const addon = this.projects.find(open);

		if (!addon) {
			return;
		}

		const files = await this.filesOf(addon);

		if (turn !== this.opening) {
			return;
		}

		this.projects.select(open);
		this.draft = null;
		this.put({ ...addon, kind: kindOf(addon), files }, addon.id);
		this.markSaved();

		if (lessonNamed(addon.lesson?.id)?.steps[addon.lesson?.step ?? 0]) {
			this.session.consoleTab = 'lesson';
		}

		await this.dress(turn);
	}

	private put(content: ImportedAddon, disk: string, fromLink = false) {
		this.session.fromLink = fromLink && !isVisual(content.kind);

		if (isVisual(content.kind)) {
			if (!this.ranPlugin) {
				this.session.open('');
			}

			this.studio.wear(content.kind, content);
		} else {
			this.session.open(
				content.source,
				content.positions,
				content.authors,
				disk,
				content.modules,
			);
		}

		this.ranPlugin = true;
		this.studio.mode = content.kind;
		flush();
	}

	private async dress(turn: number) {
		for (const kind of VISUAL_KINDS) {
			if (kind === this.studio.mode) {
				continue;
			}

			const worn = this.projects.wornAddon(kind);
			const files = worn ? await this.filesOf(worn) : [];

			if (turn !== this.opening) {
				return;
			}

			this.studio.wear(kind, worn && { source: worn.source, files });
			flush();
		}
	}

	private async filesOf(addon: SavedAddon) {
		return addon.files ? readPackFiles(addon.id) : [];
	}

	private markSaved() {
		this.savedSignature = this.signature;
		this.savedFiles = this.fileSignature();
	}

	private fileSignature(): string {
		const kind = this.studio.mode;

		return kind === 'plugin' || kind === 'theme'
			? ''
			: (this.studio.signature(kind).match(/blob:[^"]+/g) ?? []).join();
	}

	private content(): ImportedAddon {
		const kind = this.studio.mode;

		return isVisual(kind)
			? {
					kind,
					name: this.title,
					...this.studio.packed(kind),
					authors: this.projects.current?.authors,
				}
			: {
					kind,
					name: this.title,
					source: this.session.source,
					files: [],
					modules: this.session.files,
					positions: this.session.flowPositions,
					authors: this.session.authors,
				};
	}

	private async contentOf(open: OpenAddon | null): Promise<ImportedAddon | undefined> {
		if (!open || this.projects.open?.addon === open.addon) {
			return this.content();
		}

		const addon = this.projects.find(open);

		return addon && { ...addon, kind: kindOf(addon), files: await this.filesOf(addon) };
	}

	/** Saves, then goes to the Discord sign-in. */
	signIn() {
		this.saveNow();
		location.assign(this.cloud.signInUrl());
	}

	/** Signs out of the astral account. */
	async signOut() {
		await this.cloud.signOut();
	}

	/** Deletes the account's copy after asking, then signs out. */
	async deleteOnline() {
		const confirmed = await this.dialogs.confirm(
			'Delete your online copy?',
			'Projects in this browser stay.',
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

	saveNow() {
		clearTimeout(this.pendingSave);

		if (!this.ready || !this.dirty) {
			return;
		}

		const open = this.projects.open;

		if (!open) {
			this.saveDraft(this.title);

			return;
		}

		const content = this.content();

		this.projects.save(open, { ...content, files: content.files.length });

		if (this.fileSignature() !== this.savedFiles) {
			writePackFiles(open.addon, content.files);
		}

		this.history.record(open.addon, content);
		this.markSaved();
	}

	/**
	 * Saves the addon that's in no project yet into one, under its name.
	 * @param name The name.
	 * @param project The project's id, the open or first one by default.
	 */
	saveDraft(name: string, project = this.projects.home().id) {
		const content = this.content();
		const addon = this.store(project, { ...content, name: name || content.name });

		if (!addon) {
			return;
		}

		this.projects.select({ project, addon: addon.id });
		this.draft = null;

		const kind = this.studio.mode;

		if (isVisual(kind)) {
			edit(this.studio.addon(kind), (draft) => (draft.name = addon.name));
			flush();
		} else {
			this.session.keepAs(addon.id);
		}

		this.markSaved();
	}

	private store(project: string, content: ImportedAddon): SavedAddon | undefined {
		const name = this.projects.freeName(project, content.name);
		const addon = this.projects.addAddon(project, {
			...content,
			name,
			source: renamedSource(content.kind, content.source, name),
			files: content.files.length,
		});

		if (addon && content.files.length > 0) {
			writePackFiles(addon.id, content.files);
		}

		return addon;
	}

	/**
	 * Opens a saved addon in its editor.
	 * @param open Where the addon lives.
	 */
	async openAddon(open: OpenAddon) {
		if (this.projects.open?.addon === open.addon) {
			return;
		}

		this.saveNow();
		await this.show(open);
	}

	/**
	 * Puts an earlier version back into the open addon, keeping the current one as a version first.
	 * @param version The version's source, and its other files unless they stay as they are.
	 */
	restoreVersion(version: { source: string; modules?: PluginFiles }) {
		const open = this.projects.open;

		if (!open) {
			return;
		}

		const content = this.content();
		const restored = { ...content, ...version };

		this.history.record(open.addon, content, true);
		this.put(restored, open.addon);
		this.projects.save(open, {
			...restored,
			name: this.title,
			files: content.files.length,
		});
		this.history.record(open.addon, restored, true);
		this.markSaved();
	}

	private async readRemix(id: string | undefined): Promise<AddonContent | undefined> {
		if (!id) {
			return undefined;
		}

		try {
			const remix = await loadRemix(id);

			if (!remix) {
				await this.dialogs.notify(
					"Couldn't remix that addon",
					`The studio can't copy ${id}.`,
				);
			}

			return remix;
		} catch (failure) {
			await this.dialogs.notify("Couldn't remix that addon", messageOf(failure));

			return undefined;
		}
	}

	private async add(project: string, content: ImportedAddon & Pick<NewAddon, 'lesson'>) {
		const addon = this.store(project, content);

		if (addon) {
			await this.openAddon({ project, addon: addon.id });
		}
	}

	/**
	 * Makes the addon the New addon dialog asked for and opens it.
	 * @param answer Its kind, name, project, and the example, theme or marketplace addon it starts from.
	 */
	async create(answer: NewAddonAnswer) {
		this.creating = null;

		const { kind, name, project, start, remix } = answer;

		if (remix) {
			const copy = await this.readRemix(remix);

			if (copy) {
				await this.add(project, {
					...copy,
					name,
					source: renamedSource(copy.kind, copy.source, name),
				});
			}

			return;
		}

		if (!isVisual(kind)) {
			const source = (start && examples[start]) || BLANK_PLUGIN;

			await this.add(project, { kind, name, source, files: [] });

			return;
		}

		const theme = kind === 'theme' && start ? await fetchText(`themes/${start}.toml`) : '';
		const blank = this.studio.blank(kind);

		await this.add(project, { kind, name, ...blank, source: theme || blank.source });
	}

	/**
	 * Adds the plugin a lesson builds and opens it on the first step.
	 * @param id The lesson's id.
	 * @param project The project it joins, the open or first one by default.
	 * @param name What to call it, the lesson's title by default.
	 */
	async startLesson(id: string, project = this.projects.home().id, name?: string) {
		const lesson = lessonNamed(id);

		if (!lesson) {
			return;
		}

		this.creating = null;
		await this.add(project, {
			kind: 'plugin',
			name: name || lesson.title,
			source: lesson.start,
			files: [],
			lesson: { id, step: 0 },
		});
	}

	async newProject() {
		const answer = await this.dialogs.askName({
			title: 'New project',
			confirm: 'Create',
			value: 'New project',
		});

		if (answer) {
			this.projects.createProject(answer);
		}
	}

	/**
	 * Asks for a project's new name.
	 * @param id The project's id.
	 */
	async renameProject(id: string) {
		const project = this.projects.project(id);

		if (!project) {
			return;
		}

		const answer = await this.dialogs.askName({
			title: 'Rename project',
			confirm: 'Rename',
			value: project.name,
		});

		if (answer) {
			this.projects.renameProject(id, answer);
		}
	}

	/**
	 * Deletes a project after asking; an open addon in it stays in the editor as a draft.
	 * @param id The project's id.
	 */
	async removeProject(id: string) {
		const project = this.projects.project(id);

		if (!project) {
			return;
		}

		const addons = [...project.addons];
		const count = addons.length;
		const confirmed = await this.dialogs.confirm(
			`Delete ${project.name}?`,
			count === 0
				? 'It has no addons.'
				: `Its ${count === 1 ? 'addon goes' : `${count} addons go`} too. Export it first to keep a copy.`,
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		this.leave(() => this.projects.removeProject(id));

		for (const addon of addons) {
			this.forget(addon.id);
		}
	}

	private leave(remove: () => void) {
		const title = this.title;

		clearTimeout(this.pendingSave);
		remove();

		if (!this.projects.open && this.draft === null) {
			this.draft = title;
			this.markSaved();
		}
	}

	private forget(addon: string) {
		this.history.forget(addon);
		erasePackFiles(addon);
		void eraseDisk(addon).catch(() => undefined);
	}

	/**
	 * Asks for an addon's new name.
	 * @param open Where the addon lives.
	 */
	async renameAddon(open: OpenAddon) {
		const addon = this.projects.find(open);

		if (!addon) {
			return;
		}

		const answer = await this.dialogs.askName({
			title: 'Rename addon',
			confirm: 'Rename',
			value: addon.name,
		});

		if (!answer) {
			return;
		}

		if (this.projects.open?.addon === open.addon) {
			this.rename(answer);
		} else {
			this.projects.renameAddon(
				open,
				answer,
				renamedSource(kindOf(addon), addon.source, answer),
			);
		}
	}

	/**
	 * Names the addon in the editor: renames the saved one, or saves the draft under the name.
	 * @param name The new name; blank keeps the old one.
	 */
	rename(name: string) {
		const trimmed = name.trim();
		const open = this.projects.open;
		const kind = this.studio.mode;

		if (!trimmed) {
			return;
		}

		if (!open) {
			this.saveDraft(trimmed);
		} else if (isVisual(kind)) {
			edit(this.studio.addon(kind), (draft) => (draft.name = trimmed));
			flush();
			this.saveNow();
		} else {
			this.projects.renameAddon(open, trimmed);
		}
	}

	private async askPath(title: string, confirm: string, value: string) {
		const answer = (await this.dialogs.askName({ title, confirm, value }))?.trim();
		const problem =
			answer && answer in this.session.files
				? `${answer} already exists.`
				: answer && pathProblem(answer);

		if (problem) {
			await this.dialogs.notify("Couldn't use that name", problem);

			return undefined;
		}

		return answer || undefined;
	}

	/** Asks for a path and adds an empty file there to the open plugin. */
	async addFile() {
		const path = await this.askPath('New file', 'Create', 'lib/helper.lua');

		if (path) {
			this.session.keepFile(path, '');
			this.session.openPath = path;
		}
	}

	/**
	 * Asks for a file's new path.
	 * @param path Its path now.
	 */
	async renameFile(path: string) {
		if (path === MAIN_FILE) {
			return;
		}

		const next = await this.askPath('Rename file', 'Rename', path);

		if (next) {
			this.session.moveFile(path, next);
			this.session.openPath = next;
		}
	}

	/**
	 * Deletes a file of the open plugin after asking.
	 * @param path Its path.
	 */
	async removeFile(path: string) {
		if (await this.dialogs.confirm(`Delete ${path}?`, "This can't be undone.", 'Delete')) {
			this.session.moveFile(path);
		}
	}

	/**
	 * Copies an addon into its project as `<name> copy`.
	 * @param open Where the addon lives.
	 */
	async duplicateAddon(open: OpenAddon) {
		const content = await this.contentOf(open);

		if (content) {
			this.store(open.project, { ...content, name: `${content.name} copy` });
		}
	}

	/**
	 * Deletes an addon after asking; if it was open, it stays in the editor as a draft.
	 * @param open Where the addon lives.
	 */
	async removeAddon(open: OpenAddon) {
		const addon = this.projects.find(open);

		if (!addon) {
			return;
		}

		const confirmed = await this.dialogs.confirm(
			`Delete ${addon.name}?`,
			"This can't be undone.",
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		this.leave(() => this.projects.removeAddon(open));
		this.forget(open.addon);
	}

	/**
	 * Keeps a theme or pack on the phone while other addons are edited, or takes it off.
	 * @param open Where the addon lives.
	 */
	async toggleWorn(open: OpenAddon) {
		const addon = this.projects.find(open);

		if (!addon) {
			return;
		}

		const kind = kindOf(addon);

		this.projects.wear(kind, this.projects.worn[kind] === addon.id ? undefined : addon.id);
		await this.dress(this.opening);
	}

	/**
	 * The files of the addon in the editor, as astral installs them.
	 * @param options The ID and description to publish it under.
	 * @returns The built addon.
	 */
	built(options: Omit<BuildOptions, 'permissions'> = {}): BuiltAddon {
		return this.build(this.content(), options);
	}

	private build(content: AddonContent, options: Omit<BuildOptions, 'permissions'> = {}) {
		return buildAddon(content, {
			...options,
			permissions: (source) => this.session.permissionsOf(source),
		});
	}

	/**
	 * Downloads an addon: a theme's TOML, or a zip of its folder. A theme the client would reject
	 * opens as TOML with its problems instead.
	 * @param open Where the addon lives, or null for a draft.
	 */
	async exportAddon(open: OpenAddon | null) {
		const content = await this.contentOf(open);

		if (!content) {
			return;
		}

		const built = this.build(content);

		if (content.kind !== 'theme') {
			download(
				zip(built.files.map((file) => ({ ...file, name: `${built.id}/${file.name}` }))),
				`${built.id}.zip`,
			);

			return;
		}

		const text = built.files[0].text ?? '';

		if (manifestProblems('theme', built.id, text).length === 0) {
			download(new Blob([text], { type: 'application/toml' }), built.main);

			return;
		}

		if (open) {
			await this.openAddon(open);
		}

		this.studio.setView('toml');
	}

	/**
	 * Copies a link that opens an addon in another browser's studio.
	 * @param open Where the addon lives, or null for a draft.
	 */
	async shareAddon(open: OpenAddon | null) {
		const shared = await this.sharedOf(open);

		if (!shared) {
			return;
		}

		await navigator.clipboard.writeText(await sharedLink(shared));
	}

	/**
	 * A link that runs an addon in a phone's browser, for a QR code.
	 * @param open Where the addon lives, or null for a draft.
	 * @returns The link, or undefined when the addon can't be read.
	 */
	async phoneLink(open: OpenAddon | null): Promise<string | undefined> {
		const shared = await this.sharedOf(open);

		return shared && phoneLink(shared);
	}

	private async sharedOf(open: OpenAddon | null): Promise<Shared | undefined> {
		const content = await this.contentOf(open);

		return (
			content && {
				title: content.name,
				kind: content.kind,
				source: content.source,
				modules: pluginFiles(content.modules),
				positions: content.positions,
			}
		);
	}

	/**
	 * Downloads a project as a zip of every addon in it.
	 * @param id The project's id.
	 */
	async exportProject(id: string) {
		const project = this.projects.project(id);

		if (!project) {
			return;
		}

		const addons: PackedAddon[] = [];

		for (const addon of project.addons) {
			const content = await this.contentOf({ project: id, addon: addon.id });

			if (content) {
				addons.push({
					kind: content.kind,
					name: content.name,
					positions: content.positions,
					built: this.build(content),
				});
			}
		}

		download(projectArchive(project.name, addons), `${slug(project.name, 'my-addons')}.zip`);
	}

	/**
	 * Imports each file: a whole project as a new one, a single addon into a project, telling the user about any that fail.
	 * @param files Zip archives, `.lua` plugins or `.toml` themes.
	 * @param project The project single addons join, the open or first one by default.
	 */
	async importFiles(files: File[], project = this.projects.home().id) {
		for (const file of files) {
			try {
				const imported = await readImport(file);
				const target =
					imported.project === undefined
						? project
						: this.projects.createProject(imported.project).id;

				for (const addon of imported.addons) {
					this.store(target, addon);
				}
			} catch (failure) {
				await this.dialogs.notify(`Couldn't import ${file.name}`, messageOf(failure));
			}
		}
	}
}
