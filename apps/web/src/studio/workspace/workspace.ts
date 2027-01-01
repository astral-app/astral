import { createSignal, flush } from 'solid-js';

import type { AddonKind, Author } from '~/addons/types';
import { eraseDisk } from '~/studio/engine/phone-disk';
import { manifestProblems, neededApi, parseToml } from '~/studio/engine/tools';
import { download, slug, zip } from '~/studio/export';
import { examples } from '~/studio/examples';
import { lessonNamed } from '~/studio/lessons/lessons';
import { fetchText, type Session } from '~/studio/session';
import {
	phoneLink,
	isSharedLink,
	readShared,
	sharedDisk,
	sharedLink,
	sharedParts,
	shareParts,
	type Shared,
} from '~/studio/share';
import {
	copiedParts,
	isPartKind,
	PART_KINDS,
	partName,
	type BundleParts,
	type PartKind,
} from '~/studio/builders/bundle-parts';
import { amend, edit } from '~/studio/builders/editable';
import { shaderRefusal } from '~/studio/builders/phone-shader';
import type { Undoable } from '~/studio/edit-history';
import { VISUAL_KINDS, type Studio, type VisualKind } from '~/studio/studio';

import {
	buildAddon,
	renamedSource,
	type AddonContent,
	type AddonFile,
	type BuildOptions,
	type BuiltAddon,
	type PartContents,
} from './addon-files';
import { hostedAddon, hostedDisk, hostedLink, isHostedLink, readHosted } from './hosted-share';
import { projectArchive, readImport, type ImportedAddon, type PackedAddon } from './archive';
import { Cloud } from './cloud';
import { Dialogs } from './dialog-state';
import { History, versionText, type VersionContent } from './history';
import { OwnFolder, pickFolder, type FolderHost } from './own-folder';
import { holdsFiles, PackCloud, type FoundFiles } from './pack-cloud';
import { erasePackFiles, hearPackFiles, readPackFiles, writePackFiles } from './pack-store';
import {
	copiedDetails,
	creditedAuthors,
	detailsBeyond,
	type PluginDetails,
	type PluginNeeds,
} from './plugin-details';
import { mediaKey, mediaProblem, mediaType } from './plugin-media';
import { draftFiles, WornDraft, type DraftFiles } from '~/studio/worn-draft';
import { MAIN_FILE, pathProblem, pluginCode, pluginFiles } from './plugin-files';
import {
	addonsById,
	kindOf,
	Projects,
	type CloudState,
	type NewAddon,
	type OpenAddon,
	type SavedAddon,
} from './projects';
import type { Replaced } from './project-rules';
import { loadRemix, takeRemixId } from './remix';
import { onTabNews, type TabNews } from './tabs';

const BLANK_PLUGIN = `astral.toasts.success("Hello", { content = "My plugin is running." })\n`;
const SIDEBAR_KEY = 'astral.playground.sidebar';
const OLD_THEME_KEY = 'astral.playground.theme';
const SIDEBAR_MIN_WIDTH = 1180;
const AUTOSAVE_MS = 500;
const MAX_LINK_LENGTH = 1_000_000;
const MAX_QR_LENGTH = 2900;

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
	readonly cloud: Cloud = new Cloud(
		this.projects,
		(state) => this.takeAccount(state),
		() => this.packs.upload(),
	);
	readonly packs = new PackCloud(this.projects, this.cloud);
	readonly history = new History();
	/** The folder on this computer that an addon here follows. */
	readonly folder = new OwnFolder(this.folderHost());
	/** The open theme, pack, shader or bundle on the paired phone. */
	readonly worn = new WornDraft(
		(body) => this.session.sendDraft(body),
		(problem) => void this.dialogs.notify('Not on your phone any more', problem),
	);
	private wornAddon = '';
	private readonly sidebarSignal = createSignal(readSidebar());
	private readonly draftSignal = createSignal<string | null>(null);
	private readonly aroundSignal = createSignal<string | null>(null);
	private readonly creatingSignal = createSignal<NewAddonRequest | null>(null);
	private savedSignature = '';
	private savedFiles = '';
	private savedFileCount = 0;
	private opening = 0;
	private ranPlugin = false;
	private pendingSave?: ReturnType<typeof setTimeout>;
	private ready = false;

	constructor(
		private session: Session,
		private studio: Studio,
		private framed = false,
	) {
		session.signedIn = () => this.author;
	}

	private folderHost(): FolderHost {
		const written = () =>
			this.studio.mode === 'plugin'
				? JSON.stringify([
						this.session.source,
						this.session.files,
						this.session.details,
						mediaKey(this.session.media),
					])
				: this.signature;

		return {
			get signature() {
				return written();
			},
			openAddon: () => this.projects.open?.addon,
			openFromFolder: (content) => this.openFromFolder(content),
			takeFromFolder: (content) => this.takeFromFolder(content),
			askWhichWins: (folder) =>
				this.dialogs.confirm(
					`Use the version in ${folder}?`,
					'You changed this addon in the studio, and its folder changed too. Your version stays in the version history.',
					'Use the folder',
				),
			tell: (title, message) => void this.dialogs.notify(title, message),
		};
	}

	/** Opens a folder's addon, as a new version of the one of that name and kind when there is one. */
	private async openFromFolder(content: ImportedAddon): Promise<OpenAddon | undefined> {
		const project = this.projects.home();
		const before = project.addons.find(
			(addon) => addon.name === content.name && kindOf(addon) === content.kind,
		);

		if (!before) {
			await this.add(project.id, content);

			return this.projects.open ?? undefined;
		}

		const open = { project: project.id, addon: before.id };

		await this.openAddon(open);
		await this.takeFromFolder(content);

		return open;
	}

	/** Replaces what the open addon holds, keeping what it held as a version. */
	private async takeFromFolder(content: ImportedAddon) {
		const open = this.projects.open;

		if (!open) {
			return;
		}

		const before = this.content();

		this.history.record(open.addon, before, true);
		this.put({ ...content, positions: before.positions }, open.addon);
		this.saveNow();
		await this.dress((this.opening += 1));
	}

	/** Asks for a folder on this computer, opens its addon and follows what any editor saves there. */
	async followFolder() {
		try {
			const folder = await pickFolder();

			if (folder) {
				await this.folder.open(folder);
			}
		} catch (failure) {
			await this.dialogs.notify("Couldn't open that folder", messageOf(failure));
		}
	}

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

	/** @returns The bundle whose part is being edited, which keeps its other parts on the phone. */
	get around(): SavedAddon | undefined {
		return this.projects.addon(this.aroundSignal[0]() ?? undefined);
	}

	private set aroundId(value: string | null) {
		this.aroundSignal[1](() => value);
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

	private async draftOf(): Promise<DraftFiles | undefined> {
		const built = this.built();

		return (await shaderRefusal(built.files)) ? undefined : draftFiles(this.studio.mode, built);
	}

	/** Has the paired phone wear the open theme, pack, shader or bundle, or give back what it had on. */
	async toggleOnPhone() {
		if (this.worn.on) {
			await this.worn.stop();

			return;
		}

		const files = await this.draftOf();

		if (files) {
			await this.worn.start(files);
		} else {
			await this.dialogs.notify(
				"The phone can't wear this",
				'Its shader has an error that phones refuse. The editor shows it.',
			);
		}
	}

	/** Sends the edits to the phone that wears the open addon, or takes it off once another addon is open. */
	followOnPhone(addon: string) {
		if (this.wornAddon !== addon) {
			this.wornAddon = addon;
			void this.worn.stop();
		} else {
			this.worn.changed(() => this.draftOf());
		}
	}

	/** @returns What the editor holds, as text that changes with every edit. */
	get signature(): string {
		const kind = this.studio.mode;

		return isVisual(kind)
			? `${kind}:${this.studio.signature(kind)}`
			: `${kind}:${this.session.source}${JSON.stringify([this.session.files, this.session.flowPositions, this.session.details, mediaKey(this.session.media)])}`;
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

	/** @returns The open addon's source: every file of a plugin, TOML, a pack's manifest or a bundle's with its parts. */
	get source(): string {
		return versionText(this.content());
	}

	/** @returns The authors the open addon credits, whoever is signed in included. */
	get authors(): Author[] {
		return creditedAuthors(this.content().authors, this.author);
	}

	/** @returns What the open plugin's manifest says beside its name, authors and code. */
	get details(): PluginDetails {
		return this.session.details;
	}

	/** @returns Whoever is signed in, as an addon's author. */
	get author(): Author | undefined {
		const { account } = this.cloud;

		return account ? { name: account.name, id: account.id } : undefined;
	}

	async start() {
		addEventListener('pagehide', () => this.saveNow());
		addEventListener('blur', () => this.saveNow());

		const loaded = Promise.all([this.projects.load(), this.history.load()]);

		onTabNews((news) => void loaded.then(() => this.hear(news)));
		await loaded;
		this.adoptOldTheme();
		void this.cloud.start();

		try {
			await this.showFirst();
		} finally {
			this.ready = true;
		}
	}

	/**
	 * Merges the account's copy of the projects into the ones here.
	 * @param state The account's copy.
	 */
	takeAccount(state: CloudState): Promise<void> {
		return this.takeIn(
			() => this.projects.adopt(state),
			(open) => this.packs.find(open),
			state,
		);
	}

	private async hear(news: TabNews) {
		hearPackFiles(news);
		this.history.hear(news);

		if (news.change?.kind === 'projects') {
			const saved = this.projects.heard(news);

			await this.takeIn(
				() => this.projects.hear(news),
				(open) =>
					this.packs
						.find(open)
						.catch(async () => ({ files: await readPackFiles(open.id) })),
				saved,
			);
		}
	}

	/**
	 * Merges projects from the account or another tab, then shows the open addon as it is after that.
	 * The editor's unsaved edits are saved first, so they count as the newest.
	 */
	private async takeIn(
		merge: () => Replaced[],
		find: (pack: SavedAddon) => Promise<FoundFiles>,
		theirs?: CloudState,
	): Promise<void> {
		const open = this.projects.current;
		const other = open && theirs && addonsById(theirs).get(open.id);
		const found =
			other && holdsFiles(other) && other.updated > open.updated
				? await find(other)
				: undefined;

		if (this.projects.current?.id !== open?.id) {
			return this.takeIn(merge, find, theirs);
		}

		this.saveNow();

		const title = this.title;
		const before = this.projects.current?.updated;
		const phone = this.wornVersions();

		for (const { addon, unseen } of merge()) {
			this.history.rescue(addon.id, addon, unseen);
		}

		const after = this.projects.current;

		if (open && !after) {
			this.keepLostParts();
			this.draft = title;
		} else if (after && after.updated !== before && this.ready) {
			if (found) {
				this.packs.keep(after.id, found);
			}

			this.showNewer(after, found?.files ?? []);
		}

		if (this.wornVersions() !== phone) {
			await this.dress(this.opening);
		}
	}

	private showNewer(addon: SavedAddon, files: AddonFile[]) {
		const kind = kindOf(addon);

		if (isVisual(kind)) {
			this.studio.takeNewer(kind, { ...addon, files });
		} else {
			this.session.takeNewer(
				addon.source,
				addon.modules,
				addon.positions,
				addon.details,
				files,
			);
		}

		this.markSaved();
	}

	private wornVersions(): string {
		const parts = this.shownParts();

		return PART_KINDS.map((kind) => {
			const addon = this.projects.addon(parts[kind]?.id) ?? this.projects.wornAddon(kind);

			return addon ? `${addon.id}@${addon.updated}` : '';
		}).join();
	}

	private async showFirst() {
		const shared = await readShared();

		if (!shared && isSharedLink()) {
			void this.dialogs.notify("Couldn't open the link", 'It is damaged or far too large.');
		}

		const remix = await this.readRemix(takeRemixId());
		const kind = this.takeRequestedKind();
		const open = this.projects.open;

		if (await this.showHosted()) {
			return;
		}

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
			details: shared.details,
			positions: shared.positions,
			...(shared.kind === 'bundle' ? { contents: sharedParts(shared.contents) } : {}),
		};

		if (this.framed) {
			await this.showDraft(content, editorDisk(name));
		} else {
			await this.showDraft(content, await sharedDisk(shared), true);
		}
	}

	/** Opens the addon of a share link that the service holds; false when there is none to open. */
	private async showHosted(): Promise<boolean> {
		if (!isHostedLink()) {
			return false;
		}

		try {
			const shared = await readHosted();

			if (shared) {
				await this.showDraft(
					{ ...shared, name: shared.title || 'Shared addon' },
					shared.kind === 'plugin' ? hostedDisk() : undefined,
					true,
				);

				return true;
			}

			void this.dialogs.notify('This link has ended', 'Ask for a new one.');
		} catch (failure) {
			void this.dialogs.notify("Couldn't open the link", messageOf(failure));
		}

		return false;
	}

	private async showDraft(
		content: ImportedAddon,
		disk = `example:${content.name}`,
		fromLink = false,
	) {
		const turn = (this.opening += 1);

		this.projects.select(null);
		this.aroundId = null;
		this.put(content, disk, fromLink);
		this.draft = content.name;
		this.markSaved();
		await this.dress(turn);
	}

	private async show(open: OpenAddon) {
		const turn = (this.opening += 1);
		const saved = this.projects.find(open);
		const files = saved ? await this.wholeFilesOf(saved) : [];
		const addon = this.projects.find(open);

		if (!addon || !files || turn !== this.opening) {
			return;
		}

		this.projects.select(open);
		this.draft = null;
		this.leaveBundleUnlessPart(addon.id);
		this.put({ ...addon, kind: kindOf(addon), files }, addon.id);
		this.markSaved();

		if (lessonNamed(addon.lesson?.id)?.steps[addon.lesson?.step ?? 0]) {
			this.session.consoleTab = 'lesson';
		}

		await this.dress(turn);
	}

	private leaveBundleUnlessPart(addon: string) {
		const parts = Object.values(this.around?.parts ?? {});

		if (!parts.some((part) => part.id === addon)) {
			this.aroundId = null;
		}
	}

	private putParts(contents: PartContents) {
		flush();

		for (const kind of PART_KINDS) {
			const part = contents[kind];

			if (part && !this.projects.addon(part.id)) {
				this.studio.wear(kind, part);
				amend(this.studio.bundle, (bundle) => {
					bundle.parts[kind] = { id: '', name: part.name };
				});
			}
		}
	}

	private put(content: ImportedAddon, disk: string, fromLink = false) {
		this.session.fromLink = fromLink && !isVisual(content.kind);

		if (isVisual(content.kind)) {
			this.session.leaveCoEdit();

			if (!this.ranPlugin) {
				this.session.open('');
			}

			this.studio.wear(content.kind, content);
			this.putParts(content.contents ?? {});
		} else {
			this.session.open(
				content.source,
				content.positions,
				content.authors,
				disk,
				content.modules,
				content.details,
				content.files,
			);
		}

		this.ranPlugin = true;
		this.studio.mode = content.kind;
		this.studio.startHistory();
	}

	private async dress(turn: number) {
		for (const kind of PART_KINDS) {
			const part = this.shownParts()[kind];

			if (kind === this.studio.mode || part?.id === '') {
				continue;
			}

			const worn = this.projects.addon(part?.id) ?? this.projects.wornAddon(kind);
			const files = worn ? await this.filesOf(worn) : [];

			if (turn !== this.opening) {
				return;
			}

			this.studio.wear(kind, worn && { source: worn.source, files });
			flush();
		}
	}

	private shownParts() {
		return (
			(this.studio.mode === 'bundle' ? this.studio.bundle.parts : this.around?.parts) ?? {}
		);
	}

	/** A pack's files, those of this browser when the account's can't be reached. */
	private async filesOf(addon: SavedAddon): Promise<AddonFile[]> {
		if (!holdsFiles(addon)) {
			return [];
		}

		return this.packs.filesOf(addon).catch(() => readPackFiles(addon.id));
	}

	/** A pack's files, or nothing after saying that the account's can't be reached. */
	private async wholeFilesOf(addon: SavedAddon): Promise<AddonFile[] | undefined> {
		try {
			return holdsFiles(addon) ? await this.packs.filesOf(addon) : [];
		} catch (failure) {
			await this.dialogs.notify(`Couldn't open ${addon.name}`, messageOf(failure));

			return undefined;
		}
	}

	private markSaved() {
		this.savedSignature = this.signature;
		this.savedFiles = this.fileSignature();
		this.savedFileCount = this.content().files.length;
		this.ready = true;
	}

	/** How many files the open addon has once its files here are saved, those kept in other browsers included. */
	private fileCount(here: number): number {
		const saved = this.projects.current?.files ?? 0;

		return Math.max(here, saved + here - this.savedFileCount);
	}

	private fileSignature(): string {
		const kind = this.studio.mode;

		if (kind === 'plugin') {
			return mediaKey(this.session.media);
		}

		return kind === 'theme'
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
					...(kind === 'bundle' ? { contents: this.contents() } : {}),
				}
			: {
					kind,
					name: this.title,
					source: this.session.source,
					files: this.session.media,
					modules: this.session.files,
					details: this.session.details,
					positions: this.session.flowPositions,
					authors: this.session.authors,
				};
	}

	/** What the open bundle's parts hold, read from the phone, which wears them all. */
	private contents(): PartContents {
		const contents: PartContents = {};

		for (const kind of PART_KINDS) {
			const part = this.studio.bundle.parts[kind];
			const saved = this.projects.addon(part?.id);

			if (part && (saved || part.id === '')) {
				contents[kind] = {
					kind,
					id: saved?.id,
					name: this.studio.addon(kind).name,
					...this.studio.packed(kind),
					authors: saved?.authors,
				};
			}
		}

		return contents;
	}

	/** The open addon, with a bundle's saved parts read from the store, as the phone may still be changing. */
	private async openContent(): Promise<ImportedAddon> {
		const content = this.content();

		return content.contents
			? {
					...content,
					contents: { ...content.contents, ...(await this.savedContents(content)) },
				}
			: content;
	}

	private async savedContents(bundle: Pick<SavedAddon, 'parts'>): Promise<PartContents> {
		const contents: PartContents = {};

		for (const [kind, part] of this.projects.partsOf(bundle)) {
			contents[kind] = { ...part, kind, files: await this.filesOf(part) };
		}

		return contents;
	}

	private async contentOf(open: OpenAddon | null): Promise<ImportedAddon | undefined> {
		if (!open || this.projects.open?.addon === open.addon) {
			return this.openContent();
		}

		const addon = this.projects.find(open);

		if (!addon) {
			return undefined;
		}

		const kind = kindOf(addon);
		const content = { ...addon, kind, files: await this.filesOf(addon) };

		return kind === 'bundle'
			? { ...content, contents: await this.savedContents(addon) }
			: content;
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

		const files = this.fileCount(content.files.length);
		const filesChanged = this.fileSignature() !== this.savedFiles;

		if (filesChanged) {
			writePackFiles(open.addon, content.files);
		}

		this.projects.save(
			open,
			{ ...content, files },
			filesChanged && content.files.length >= files,
		);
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
			amend(this.studio.addon(kind), (draft) => (draft.name = addon.name));

			if (addon.parts) {
				const parts = copiedParts(addon.parts);

				amend(this.studio.bundle, (bundle) => (bundle.parts = parts));
			}

			flush();
		} else {
			this.session.keepAs(addon.id);
		}

		this.markSaved();
	}

	private store(project: string, content: ImportedAddon): SavedAddon | undefined {
		const parts = content.contents && this.storeParts(project, content.name, content.contents);
		const name = this.projects.freeName(project, content.name);
		const addon = this.projects.addAddon(project, {
			...content,
			...(content.kind === 'bundle' ? { parts: parts ?? content.parts ?? {} } : {}),
			...(content.details
				? { details: detailsBeyond(content.details, this.needsOf(content)) }
				: {}),
			name,
			source: renamedSource(content.kind, content.source, name),
			files: content.files.length,
		});

		if (addon && content.files.length > 0) {
			writePackFiles(addon.id, content.files);
		}

		return addon;
	}

	/** Links a bundle's parts to the addons they are, adding those the projects don't have yet. */
	private storeParts(project: string, bundle: string, contents: PartContents): BundleParts {
		const parts: BundleParts = {};

		for (const kind of PART_KINDS) {
			const part = contents[kind];
			const name = part?.name === bundle ? partName(bundle, kind) : part?.name;
			const addon =
				part &&
				(this.projects.addon(part.id) ??
					this.store(project, { ...part, name: name ?? '' }));

			if (addon) {
				parts[kind] = { id: addon.id, name: addon.name };
			}
		}

		return parts;
	}

	/**
	 * Puts a theme or pack into the open bundle, or takes the one it has out.
	 * @param kind Which part.
	 * @param id The saved addon, or nothing to leave the bundle without that part.
	 */
	async setPart(kind: PartKind, id?: string) {
		const addon = this.projects.addon(id);

		edit(this.studio.bundle, (bundle) => {
			if (addon) {
				bundle.parts[kind] = { id: addon.id, name: addon.name };
			} else {
				delete bundle.parts[kind];
			}
		});
		flush();
		await this.dress((this.opening += 1));
	}

	/** The changes made in the open builder, to step through. */
	readonly builderSteps: Undoable = {
		edits: () => this.studio.edits,
		undo: () => this.travelBuilder(1),
		redo: () => this.travelBuilder(-1),
		travel: (steps) => this.travelBuilder(steps),
	};

	private travelBuilder(steps: number) {
		this.studio.travel(steps);

		if (this.studio.mode === 'bundle') {
			void this.dress((this.opening += 1));
		}
	}

	private savedBundle(): OpenAddon | null {
		if (!this.projects.open) {
			this.saveDraft(this.title);
		}

		return this.projects.open;
	}

	/**
	 * Makes an empty theme or pack for the open bundle and opens it in its builder.
	 * @param kind Which part.
	 */
	async newPart(kind: PartKind) {
		const open = this.savedBundle();
		const name = partName(this.title, kind);
		const addon = open && this.store(open.project, { kind, name, ...this.studio.blank(kind) });

		if (addon) {
			await this.setPart(kind, addon.id);
			await this.editPart(kind);
		}
	}

	/**
	 * Opens a part of the open bundle in its own builder, with the bundle's other parts still on the phone.
	 * @param kind Which part.
	 */
	async editPart(kind: PartKind) {
		const bundle = this.savedBundle();
		const part = this.studio.bundle.parts[kind];
		const place = part && this.projects.placeOf(part.id);

		if (bundle && place) {
			this.saveNow();
			this.aroundId = bundle.addon;
			await this.openAddon(place);
		}
	}

	/** Goes back from a part to the bundle it was opened from. */
	async backToBundle() {
		const place = this.around && this.projects.placeOf(this.around.id);

		if (place) {
			await this.openAddon(place);
		}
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
		void this.folder.look();
	}

	/**
	 * Puts an earlier version back into the open addon, keeping the current one as a version first.
	 * @param version The version's source, and its other files or parts unless they stay as they are.
	 */
	async restoreVersion(version: VersionContent) {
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
			files: this.fileCount(content.files.length),
		});
		this.history.record(open.addon, restored, true);
		this.markSaved();
		await this.dress((this.opening += 1));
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

	/**
	 * Edits another studio's plugin live with it, as an addon of its own beside the ones here.
	 * @param code The code that studio shows.
	 */
	async joinCoEdit(code: string) {
		await this.session.joinCoEdit(
			code,
			async ({ [MAIN_FILE]: source, ...modules }, name, files) => {
				const addon = this.store(this.projects.home().id, {
					kind: 'plugin',
					name: name ?? 'Shared addon',
					source,
					files,
					modules,
				});
				const place = addon && this.projects.placeOf(addon.id);

				if (place) {
					await this.openAddon(place);
				}

				return addon?.id;
			},
		);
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

		await this.dress((this.opening += 1));
	}

	private leave(remove: () => void) {
		const title = this.title;

		clearTimeout(this.pendingSave);
		remove();

		if (!this.projects.open && this.draft === null) {
			this.keepLostParts();
			this.draft = title;
			this.markSaved();
		}
	}

	/** A bundle that stays as a draft keeps what the phone wears of the parts deleted with it. */
	private keepLostParts() {
		if (this.studio.mode !== 'bundle') {
			return;
		}

		amend(this.studio.bundle, (bundle) => {
			for (const part of Object.values(bundle.parts)) {
				part.id = this.projects.addon(part.id) ? part.id : '';
			}
		});
		flush();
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

	private async askPath(
		title: string,
		confirm: string,
		value: string,
		problemOf: (path: string) => string | undefined = pathProblem,
	) {
		const answer = (await this.dialogs.askName({ title, confirm, value }))?.trim();
		const taken =
			answer &&
			(answer in this.session.files ||
				this.session.media.some(({ name }) => name === answer));
		const problem = taken ? `${answer} already exists.` : answer && problemOf(answer);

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
	 * Adds pictures and sounds to the open plugin and shows the last one, or says why it can't have them.
	 * @param files The files, named by their path in the plugin's folder.
	 */
	async addMedia(files: AddonFile[]) {
		const names = new Set(files.map(({ name }) => name));
		const kept = this.session.media.filter(({ name }) => !names.has(name));
		const problem = mediaProblem([...kept, ...files]);
		const last = files.at(-1);

		if (problem) {
			await this.dialogs.notify("Couldn't add the files", problem);
		} else if (last) {
			this.session.keepMedia(files);
			this.session.openPath = last.name;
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

		const file = this.session.media.find(({ name }) => name === path);
		const next = await this.askPath(
			'Rename file',
			'Rename',
			path,
			file &&
				((name) =>
					mediaType(name) === mediaType(path)
						? mediaProblem([{ ...file, name }])
						: `Keep .${path.split('.').at(-1)} at the end.`),
		);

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
			this.store(open.project, {
				...content,
				details: copiedDetails(content.details),
				name: `${content.name} copy`,
			});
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
			this.deletionText(open.addon),
			'Delete',
		);

		if (!confirmed) {
			return;
		}

		this.leave(() => this.projects.removeAddon(open));
		this.forget(open.addon);
		await this.dress((this.opening += 1));
	}

	private deletionText(addon: string): string {
		const bundles = this.projects.bundlesWith(addon).map((bundle) => bundle.name);

		return bundles.length > 0
			? `${bundles.join(' and ')} will go without it. This can't be undone.`
			: "This can't be undone.";
	}

	/**
	 * Keeps a theme, a pack or all of a bundle's parts on the phone while other addons are edited, or takes it off.
	 * @param open Where the addon lives.
	 */
	async toggleWorn(open: OpenAddon) {
		const addon = this.projects.find(open);

		if (!addon) {
			return;
		}

		const kind = kindOf(addon);
		const worn = this.projects.isWorn(addon);
		const addons = isPartKind(kind) ? ([[kind, addon]] as const) : this.projects.partsOf(addon);

		for (const [part, { id }] of addons) {
			this.projects.wear(part, worn ? undefined : id);
		}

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

	/**
	 * What the open plugin's code needs its manifest to say.
	 * @returns The oldest API version it runs on and its permissions.
	 */
	pluginNeeds(): PluginNeeds {
		return this.needsOf({ source: this.session.source, modules: this.session.files });
	}

	private needsOf({ source, modules = {} }: Pick<AddonContent, 'source' | 'modules'>) {
		const code = pluginCode(source, modules);

		return {
			min_api_version: neededApi(code),
			permissions: this.session.permissionsOf(code),
		};
	}

	private build(content: AddonContent, options: Omit<BuildOptions, 'permissions'> = {}) {
		return buildAddon(content, {
			author: this.author,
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

		if (content.contents && Object.keys(content.contents).length === 0) {
			await this.dialogs.notify(
				`Couldn't export ${content.name}`,
				'Put at least one theme or pack in the bundle first.',
			);

			return;
		}

		const built = this.build(content);
		const refusal = await shaderRefusal(built.files);

		if (refusal) {
			await this.dialogs.notify(`Couldn't export ${content.name}`, refusal);

			return;
		}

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
		const content = await this.contentOf(open);

		if (!content) {
			return;
		}

		if (!holdsFiles(content)) {
			const link = await sharedLink(this.sharedAs(content));

			if (link.length <= MAX_LINK_LENGTH) {
				await navigator.clipboard.writeText(link);

				return;
			}
		}

		if (holdsFiles(content) || content.kind === 'bundle') {
			await this.shareFiles(content);
		} else {
			await this.tooBigForLink(content.name);
		}
	}

	private tooBigForLink(name: string) {
		return this.dialogs.notify(
			`${name} is too big for a link`,
			'Export it and send the file instead.',
		);
	}

	/** Shares an addon with files through the account, and says how long the link lasts. */
	private async shareFiles(content: ImportedAddon) {
		if (!this.cloud.signedIn) {
			await this.dialogs.notify(
				`Sign in to share ${content.name}`,
				'Its files are too big for a link, so your astral account keeps them for it. You can also export it and send the file.',
			);

			return;
		}

		try {
			const { document, packed } = await hostedAddon(content);
			const shared = await this.packs.share(document, packed);

			if (!shared) {
				await this.tooBigForLink(content.name);

				return;
			}

			const link = hostedLink(shared.id);
			const until = new Date(shared.expires_at).toLocaleDateString([], { dateStyle: 'long' });
			const copied = await navigator.clipboard.writeText(link).then(
				() => true,
				() => false,
			);

			await this.dialogs.notify(
				copied ? 'Link copied' : 'Copy this link',
				`${copied ? '' : `${link} `}Anyone with it can open ${content.name} until ${until}.`,
			);
		} catch (failure) {
			await this.dialogs.notify(`Couldn't share ${content.name}`, messageOf(failure));
		}
	}

	/**
	 * A link that runs an addon in a phone's browser, for a QR code.
	 * @param open Where the addon lives, or null for a draft.
	 * @returns The link, or undefined when the addon can't be read.
	 */
	async phoneLink(open: OpenAddon | null): Promise<string | undefined> {
		const shared = await this.sharedOf(open);

		const link = shared && (await phoneLink(shared));

		if (link && link.length > MAX_QR_LENGTH) {
			await this.dialogs.notify(
				`${shared.title} is too big for a QR code`,
				'Copy its share link and open that on the phone instead.',
			);

			return undefined;
		}

		return link;
	}

	private async sharedOf(open: OpenAddon | null): Promise<Shared | undefined> {
		const content = await this.contentOf(open);

		return content && this.sharedAs(content);
	}

	private sharedAs(content: ImportedAddon): Shared {
		return {
			title: content.name,
			kind: content.kind,
			source: content.source,
			modules: pluginFiles(content.modules),
			details: content.details,
			positions: content.positions,
			...(content.contents ? { contents: shareParts(content.contents) } : {}),
		};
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
					id: addon.id,
					kind: content.kind,
					name: content.name,
					positions: content.positions,
					parts: addon.parts,
					built: this.build(content),
				});
			}
		}

		download(projectArchive(project.name, addons), `${slug(project.name, 'my-addons')}.zip`);
	}

	/** Adds imported addons, bundles last, so a bundle finds the parts its project came with. */
	private storeImported(project: string, addons: ImportedAddon[]) {
		const stored = new Map<string, string>();

		for (const addon of addons.filter(({ kind }) => kind !== 'bundle')) {
			const saved = this.store(project, addon);

			if (saved && addon.folder) {
				stored.set(addon.folder, saved.id);
			}
		}

		for (const bundle of addons.filter(({ kind }) => kind === 'bundle')) {
			const contents = Object.fromEntries(
				Object.entries(bundle.contents ?? {}).map(([kind, part]) => [
					kind,
					{ ...part, id: stored.get(part.folder ?? '') },
				]),
			);

			this.store(project, { ...bundle, contents });
		}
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

				this.storeImported(target, imported.addons);
			} catch (failure) {
				await this.dialogs.notify(`Couldn't import ${file.name}`, messageOf(failure));
			}
		}
	}
}
