import { createSignal, createStore, flush, snapshot } from 'solid-js';

import type { AddonKind, Author } from '~/addons/types';
import type { BundleParts, PartKind } from '~/studio/builders/bundle-parts';
import type { Positions } from '~/studio/flow/scene';

import { changeStored, readStored as readStoredText } from './opfs-store';
import type { PluginDetails } from './plugin-details';
import type { PluginFiles } from './plugin-files';
import { askRules, type Held, type Replaced, type Shelf } from './project-rules';
import type { TabNews } from './tabs';

const STORAGE_KEY = 'astral.playground.collections';
const FIRST_PROJECT = 'My addons';

export type GithubLink = {
	repository: string;
	branch: string;
	folder: string;
	base?: string;
	synced?: string;
	name?: string;
};
export type LessonProgress = { id: string; step: number };
export type SavedAddon = {
	id: string;
	kind?: AddonKind;
	name: string;
	source: string;
	files?: number;
	/** The names of the account's stored files that hold a pack's files. */
	stored?: string[];
	modules?: PluginFiles;
	/** What a plugin's manifest says beside its name, authors and code. */
	details?: PluginDetails;
	positions?: Positions;
	authors?: Author[];
	parts?: BundleParts;
	github?: GithubLink;
	lesson?: LessonProgress;
	updated: number;
};
export type NewAddon = Pick<SavedAddon, 'kind' | 'name' | 'source'> &
	Partial<
		Pick<
			SavedAddon,
			'files' | 'modules' | 'details' | 'positions' | 'authors' | 'parts' | 'lesson'
		>
	>;
export type Project = {
	id: string;
	name: string;
	addons: SavedAddon[];
	expanded: boolean;
	updated: number;
};
export type OpenAddon = { project: string; addon: string };
export type Worn = Partial<Record<AddonKind, string>>;

type StoredProject = Omit<Project, 'addons'> & { plugins: SavedAddon[] };
export type CloudState = { collections: StoredProject[]; deleted: Record<string, number> };

/**
 * What an addon is.
 * @param addon The saved addon.
 * @returns Its kind, plugin when it was saved without one.
 */
export function kindOf(addon: Pick<SavedAddon, 'kind'>): AddonKind {
	return addon.kind ?? 'plugin';
}

function isFilled(table: object | undefined): boolean {
	return Object.keys(table ?? {}).length > 0;
}

function newId(): string {
	return crypto.randomUUID();
}

/**
 * Every addon in a copy of the projects.
 * @param state The copy.
 * @returns The addons by id.
 */
export function addonsById(state: CloudState): Map<string, SavedAddon> {
	return new Map(
		state.collections.flatMap(({ plugins }) => plugins.map((addon) => [addon.id, addon])),
	);
}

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

function emptyProject(name: string): Project {
	return { id: newId(), name, addons: [], expanded: true, updated: Date.now() };
}

function projectIn(state: Held, id: string): Project | undefined {
	return state.projects.find((project) => project.id === id);
}

function addonIn(state: Held, open: OpenAddon): SavedAddon | undefined {
	return projectIn(state, open.project)?.addons.find((addon) => addon.id === open.addon);
}

function initialState(): Held {
	return { projects: [emptyProject(FIRST_PROJECT)], open: null, deleted: {}, worn: {} };
}

export class Projects {
	private state: Held;
	private setState: (write: (draft: Held) => void) => void;
	private readonly count = createSignal(0);
	private readonly seen = new Map<string, Set<number>>();
	private readonly synced = new Map<string, number>();

	constructor() {
		const [state, setState] = createStore(initialState());

		this.state = state;
		this.setState = setState;
	}

	async load() {
		const text = await readStoredText(STORAGE_KEY);
		const loaded = text ? askRules('read', { text }) : null;

		if (loaded) {
			this.update((draft) => Object.assign(draft, loaded));
			this.notice(loaded.projects.flatMap((project) => project.addons));
		}
	}

	private notice(addons: Iterable<SavedAddon>) {
		for (const { id, updated } of addons) {
			this.seen.set(id, (this.seen.get(id) ?? new Set()).add(updated));
		}
	}

	/** @returns Every project, in sidebar order. */
	get projects(): Project[] {
		return this.state.projects;
	}

	/** @returns The addon being edited, if it's saved. */
	get open(): OpenAddon | null {
		return this.state.open;
	}

	/** @returns The addon of each kind that stays on the phone while another is edited. */
	get worn(): Worn {
		return this.state.worn;
	}

	/** @returns When each removed project or addon was deleted, by id. */
	get deleted(): Record<string, number> {
		return this.state.deleted;
	}

	/** @returns A counter that ticks on every change worth syncing. */
	get changes(): number {
		return this.count[0]();
	}

	private update(write: (draft: Held) => void) {
		this.setState((draft) => {
			write(draft);
		});
		flush();
	}

	private persist() {
		this.notice(this.projects.flatMap((project) => project.addons));
		this.count[1]((value) => value + 1);
		flush();
		this.store();
	}

	private store() {
		const text = askRules('write', { held: snapshot(this.state) });

		changeStored(STORAGE_KEY, { kind: 'projects', text });
	}

	/**
	 * The state the cloud keeps: projects and tombstones, as plain data.
	 * @returns A copy safe to send.
	 */
	cloudState(): CloudState {
		const { projects, deleted } = snapshot(this.state);

		return askRules('cloud', { projects, deleted });
	}

	/**
	 * Merges the account's copy into the projects here, which may have changed while it was asked for.
	 * @param theirs The account's projects and tombstones.
	 * @returns The versions of addons that lost to newer ones.
	 */
	adopt(theirs: CloudState): Replaced[] {
		const replaced = this.merge(theirs, Object.fromEntries(this.synced));

		for (const { id, updated } of addonsById(theirs).values()) {
			this.synced.set(id, updated);
		}

		this.store();

		return replaced;
	}

	/**
	 * Merges what another tab saved into the projects here.
	 * @param news The other tab's change.
	 * @returns The versions of addons that lost to newer ones.
	 */
	hear(news: TabNews): Replaced[] {
		const saved = this.heard(news);

		return saved ? this.merge(saved) : [];
	}

	private merge(theirs: CloudState, synced?: Record<string, number>): Replaced[] {
		const { projects, deleted, open } = snapshot(this.state);
		const seen = Object.fromEntries(
			[...this.seen].map(([id, versions]) => [id, [...versions]]),
		);
		const now_ms = Date.now();
		const { replaced, ...merged } = askRules('adopt', {
			projects,
			deleted,
			open,
			theirs,
			seen,
			synced,
			now_ms,
		});

		this.notice(addonsById(theirs).values());
		this.update((draft) => {
			Object.assign(draft, merged);
		});

		return replaced;
	}

	private shelves(): Shelf[] {
		return this.projects.map(({ id, addons }) => ({
			id,
			addons: addons.map((addon) => addon.id),
		}));
	}

	/**
	 * @param id The project's id.
	 * @returns The project, if it exists.
	 */
	project(id: string): Project | undefined {
		return projectIn(this.state, id);
	}

	/**
	 * @param open Where the addon lives.
	 * @returns The addon, if it exists.
	 */
	find(open: OpenAddon): SavedAddon | undefined {
		return addonIn(this.state, open);
	}

	/** @returns The saved addon being edited. */
	get current(): SavedAddon | undefined {
		return this.open ? this.find(this.open) : undefined;
	}

	/** @returns The project holding the addon being edited. */
	get currentProject(): Project | undefined {
		return this.open ? this.project(this.open.project) : undefined;
	}

	/**
	 * Where a new addon goes when nothing says otherwise: the open project, else the first, made if there is none.
	 * @returns The project.
	 */
	home(): Project {
		return this.currentProject ?? this.projects[0] ?? this.createProject(FIRST_PROJECT);
	}

	/**
	 * The addon of a kind kept on the phone while another is edited.
	 * @param kind The kind.
	 * @returns The addon, or nothing when none is kept or it's gone.
	 */
	wornAddon(kind: AddonKind): SavedAddon | undefined {
		const addon = this.addon(this.worn[kind]);

		return addon && kindOf(addon) === kind ? addon : undefined;
	}

	/**
	 * Whether an addon stays on the phone while others are edited; a bundle does while all its parts do.
	 * @param addon The saved addon.
	 * @returns True when it's kept on the phone.
	 */
	isWorn(addon: SavedAddon): boolean {
		const kind = kindOf(addon);

		if (kind !== 'bundle') {
			return this.worn[kind] === addon.id;
		}

		const parts = this.partsOf(addon);

		return parts.length > 0 && parts.every(([part, saved]) => this.worn[part] === saved.id);
	}

	/**
	 * Finds an addon wherever it lives.
	 * @param id The addon's id.
	 * @returns The addon, or nothing when it's gone.
	 */
	addon(id: string | undefined): SavedAddon | undefined {
		return id
			? this.projects.flatMap((project) => project.addons).find((addon) => addon.id === id)
			: undefined;
	}

	/**
	 * Finds which project holds an addon.
	 * @param id The addon's id.
	 * @returns Where it lives, or nothing when it's gone.
	 */
	placeOf(id: string): OpenAddon | undefined {
		const home = this.projects.find((project) =>
			project.addons.some((addon) => addon.id === id),
		);

		return home && { project: home.id, addon: id };
	}

	/**
	 * The addons a bundle is made of, without those that were deleted since.
	 * @param bundle The saved bundle.
	 * @returns Each part's kind and addon.
	 */
	partsOf(bundle: Pick<SavedAddon, 'parts'>): [PartKind, SavedAddon][] {
		return Object.entries(bundle.parts ?? {}).flatMap(([kind, part]) => {
			const addon = this.addon(part.id);

			return addon ? [[kind as PartKind, addon] as [PartKind, SavedAddon]] : [];
		});
	}

	/**
	 * The bundles an addon is a part of.
	 * @param id The addon's id.
	 * @returns Those bundles.
	 */
	bundlesWith(id: string): SavedAddon[] {
		return this.projects
			.flatMap((project) => project.addons)
			.filter((addon) => Object.values(addon.parts ?? {}).some((part) => part.id === id));
	}

	/**
	 * Keeps an addon on the phone while others are edited, or takes it off. Not synced.
	 * @param kind The addon's kind; one of each kind can be kept.
	 * @param addon The addon's id, or nothing to take it off.
	 */
	wear(kind: AddonKind, addon: string | undefined) {
		this.update((draft) => {
			if (addon) {
				draft.worn[kind] = addon;
			} else {
				delete draft.worn[kind];
			}
		});
		this.store();
	}

	/**
	 * Adds an empty, expanded project at the end.
	 * @param name The name; a number is added if it's taken.
	 * @returns The new project.
	 */
	createProject(name: string): Project {
		const taken = this.projects.map((entry) => entry.name);
		const project = emptyProject(uniqueName(name, taken));

		this.update((draft) => {
			draft.projects.push(project);
		});
		this.persist();

		return project;
	}

	/**
	 * @param id The project's id.
	 * @param name Its new name.
	 */
	renameProject(id: string, name: string) {
		this.changeProject(id, (project) => {
			project.name = name;
		});
	}

	private changeProject(id: string, change: (project: Project) => void) {
		if (!this.project(id)) {
			return;
		}

		this.update((draft) => {
			const project = projectIn(draft, id);

			if (project) {
				change(project);
				project.updated = Date.now();
			}
		});
		this.persist();
	}

	private changeAddon(open: OpenAddon, change: (addon: SavedAddon) => void) {
		if (!this.find(open)) {
			return;
		}

		this.update((draft) => {
			const addon = addonIn(draft, open);

			if (addon) {
				change(addon);
				addon.updated = Date.now();
			}
		});
		this.persist();
	}

	/**
	 * Deletes a project and its addons, leaving tombstones so the cloud deletes them too.
	 * @param id The project's id.
	 */
	removeProject(id: string) {
		this.update((draft) => {
			const now = Date.now();

			for (const addon of projectIn(draft, id)?.addons ?? []) {
				draft.deleted[addon.id] = now;
			}

			draft.deleted[id] = now;
			draft.projects = draft.projects.filter((project) => project.id !== id);

			if (draft.open?.project === id) {
				draft.open = null;
			}
		});
		this.persist();
	}

	/**
	 * Moves a project in front of another one or to the end of the sidebar.
	 * @param id The project's id.
	 * @param before The id of the project it goes in front of.
	 */
	moveProject(id: string, before?: string) {
		const shelves = askRules('move_project', { shelves: this.shelves(), id, before });

		if (!shelves) {
			return;
		}

		const places = new Map(shelves.map((shelf, place) => [shelf.id, place]));

		this.update((draft) => {
			draft.projects.sort(
				(first, second) => (places.get(first.id) ?? 0) - (places.get(second.id) ?? 0),
			);
		});
		this.persist();
	}

	/**
	 * Expands or collapses a project in the sidebar. Not synced.
	 * @param id The project's id.
	 */
	toggle(id: string) {
		this.update((draft) => {
			const project = projectIn(draft, id);

			if (project) {
				project.expanded = !project.expanded;
			}
		});
		this.store();
	}

	/**
	 * The name an addon gets in a project: its own, or with a number when the project already has it.
	 * @param project The project's id.
	 * @param name The wanted name.
	 * @returns The free name.
	 */
	freeName(project: string, name: string): string {
		return uniqueName(name, this.project(project)?.addons.map((entry) => entry.name) ?? []);
	}

	/**
	 * Adds an addon to a project and expands it.
	 * @param projectId The project's id.
	 * @param content The addon; a number is added to its name if the project already has it.
	 * @returns The new addon, or nothing when the project is gone.
	 */
	addAddon(projectId: string, content: NewAddon): SavedAddon | undefined {
		if (!this.project(projectId)) {
			return undefined;
		}

		const addon: SavedAddon = {
			id: newId(),
			kind: kindOf(content),
			name: this.freeName(projectId, content.name),
			source: content.source,
			...(content.files ? { files: content.files } : {}),
			...(isFilled(content.modules) ? { modules: { ...content.modules } } : {}),
			...(isFilled(content.details)
				? { details: structuredClone(snapshot(content.details)) }
				: {}),
			positions: structuredClone(snapshot(content.positions ?? {})),
			...(content.authors?.length
				? { authors: structuredClone(snapshot(content.authors)) }
				: {}),
			...(content.parts ? { parts: structuredClone(snapshot(content.parts)) } : {}),
			...(content.lesson ? { lesson: { ...content.lesson } } : {}),
			updated: Date.now(),
		};

		this.changeProject(projectId, (project) => {
			project.addons.push(addon);
			project.expanded = true;
		});

		return addon;
	}

	/**
	 * Remembers how far an addon's lesson got.
	 * @param open Where the addon lives.
	 * @param step The index of the step to do next.
	 */
	reachStep(open: OpenAddon, step: number) {
		this.changeAddon(open, (addon) => {
			if (addon.lesson) {
				addon.lesson = { ...addon.lesson, step };
			}
		});
	}

	/**
	 * Writes what the editor holds into a saved addon.
	 * @param open Where the addon lives.
	 * @param content Its name, source, other files, manifest details, Flow positions, parts and file count.
	 * @param filesChanged True when the account's copy of its files is out of date.
	 */
	save(
		open: OpenAddon,
		content: Omit<NewAddon, 'kind' | 'authors' | 'lesson'>,
		filesChanged = false,
	) {
		const positions = structuredClone(snapshot(content.positions ?? {}));
		const parts = structuredClone(snapshot(content.parts));
		const details = structuredClone(snapshot(content.details));

		this.changeAddon(open, (addon) => {
			addon.name = content.name;
			addon.source = content.source;
			addon.positions = positions;

			if (filesChanged) {
				delete addon.stored;
			}

			if (content.files) {
				addon.files = content.files;
			} else {
				delete addon.files;
			}

			if (content.parts) {
				addon.parts = parts;
			}

			if (isFilled(details)) {
				addon.details = details;
			} else {
				delete addon.details;
			}

			if (isFilled(content.modules)) {
				addon.modules = { ...content.modules };
			} else {
				delete addon.modules;
			}
		});
	}

	/**
	 * Lists where the account keeps a pack's files, unless the pack changed meanwhile.
	 * @param id The pack's id.
	 * @param stored The names of the stored files.
	 * @param updated When the pack that was stored last changed.
	 */
	noteStored(id: string, stored: string[], updated: number) {
		const place = this.placeOf(id);

		if (place && this.addon(id)?.updated === updated) {
			this.changeAddon(place, (addon) => {
				addon.stored = stored;
			});
		}
	}

	/**
	 * Marks the account's copy of a pack's files as out of date.
	 * @param id The pack's id.
	 */
	forgetStored(id: string) {
		const place = this.placeOf(id);

		if (place) {
			this.changeAddon(place, (addon) => {
				delete addon.stored;
			});
		}
	}

	/**
	 * What another tab saved.
	 * @param news The other tab's change.
	 * @returns Its projects, or nothing when it changed something else.
	 */
	heard({ key, change }: TabNews): CloudState | undefined {
		const held =
			key === STORAGE_KEY && change?.kind === 'projects'
				? askRules('read', { text: change.text })
				: null;

		return held ? askRules('cloud', held) : undefined;
	}

	/**
	 * @param open Where the addon lives.
	 * @param name Its new name.
	 * @param source Its source under that name, for kinds whose source carries the name.
	 */
	renameAddon(open: OpenAddon, name: string, source?: string) {
		this.changeAddon(open, (addon) => {
			addon.name = name;
			addon.source = source ?? addon.source;
		});
	}

	/**
	 * @param open Where the addon lives.
	 * @param link The repository folder it syncs with, or nothing to unlink it.
	 */
	linkGithub(open: OpenAddon, link: GithubLink | undefined) {
		this.changeAddon(open, (addon) => {
			addon.github = link;
		});
	}

	/**
	 * Moves an addon into a project, in front of another addon or at the end.
	 * @param open Where the addon lives.
	 * @param project The project it goes to, which may be its own.
	 * @param before The id of the addon it goes in front of.
	 */
	moveAddon(open: OpenAddon, project: string, before?: string) {
		const found = this.find(open);
		const shelves = askRules('move_addon', {
			shelves: this.shelves(),
			id: open.addon,
			project,
			before,
		});
		const order = shelves?.find(({ id }) => id === project)?.addons;

		if (!found || !order) {
			return;
		}

		const now = Date.now();
		const addon = { ...structuredClone(snapshot(found)), updated: now };

		this.update((draft) => {
			const from = projectIn(draft, open.project);
			const target = projectIn(draft, project);

			if (!from || !target) {
				return;
			}

			from.addons = from.addons.filter((entry) => entry.id !== open.addon);

			const addons = new Map([...target.addons, addon].map((entry) => [entry.id, entry]));

			target.addons = order.flatMap((id) => addons.get(id) ?? []);
			target.expanded = true;
			target.updated = now;

			if (draft.open?.addon === open.addon) {
				draft.open = { project, addon: open.addon };
			}
		});
		this.persist();
	}

	/**
	 * Deletes an addon, leaving a tombstone so the cloud deletes it too.
	 * @param open Where the addon lives.
	 */
	removeAddon(open: OpenAddon) {
		if (!this.project(open.project)) {
			return;
		}

		this.update((draft) => {
			const project = projectIn(draft, open.project);

			if (!project) {
				return;
			}

			draft.deleted[open.addon] = Date.now();
			project.addons = project.addons.filter((addon) => addon.id !== open.addon);

			if (draft.open?.addon === open.addon) {
				draft.open = null;
			}
		});
		this.persist();
	}

	/**
	 * Marks which saved addon the editor shows, or none for an unsaved draft.
	 * @param open Where the addon lives, or null.
	 */
	select(open: OpenAddon | null) {
		this.update((draft) => {
			draft.open = open;
		});
		this.store();
	}
}
