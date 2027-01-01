import type * as LoroLibrary from 'loro-crdt/web';
import type { LoroDoc, LoroText, UndoManager, VersionVector } from 'loro-crdt/web';

import type { AddonFile } from '~/studio/workspace/addon-files';
import { MAIN_FILE, pluginFiles, type PluginFiles } from '~/studio/workspace/plugin-files';
import { pluginMedia } from '~/studio/workspace/plugin-media';

type Loro = typeof LoroLibrary;

type StartLoro = (options: { module_or_path: URL }) => Promise<unknown>;

let loro: Promise<Loro> | undefined;

async function startLoro(): Promise<Loro> {
	const [library, { default: wasm }] = await Promise.all([
		import('loro-crdt/web'),
		import('loro-crdt/web/loro_wasm_bg.wasm?url'),
	]);

	const { default: start } = library as unknown as { default: StartLoro };

	await start({ module_or_path: new URL(wasm, import.meta.url) });

	return library;
}

function loadLoro(): Promise<Loro> {
	loro ??= startLoro();
	loro.catch(() => {
		loro = undefined;
	});

	return loro;
}

const MAIN_TEXT = 'source';
const PATHS = 'files';
const MEDIA = 'media';
const ABOUT = 'about';
const NAME = 'name';
const MOST_COMMITS = 20_000;
const COMPARED_LETTER_BY_LETTER = 4000;

function textName(path: string): string {
	return path === MAIN_FILE ? MAIN_TEXT : `file:${encodeURIComponent(path)}`;
}

function isSame(first: PluginFiles, second: PluginFiles): boolean {
	const paths = Object.keys(first);

	return (
		paths.length === Object.keys(second).length &&
		paths.every((path) => first[path] === second[path])
	);
}

function isSameFile(first: Uint8Array, second: Uint8Array): boolean {
	return (
		first === second ||
		(first.length === second.length && first.every((byte, index) => byte === second[index]))
	);
}

function isInsidePair(text: string, index: number): boolean {
	return index > 0 && index < text.length && (text.codePointAt(index - 1) ?? 0) > 0xffff;
}

/** Changes a shared text into another. Only a short stretch is compared letter by letter, which takes minutes for a long one. */
function change(text: LoroText, after: string) {
	const before = text.toString();
	const shorter = Math.min(before.length, after.length);
	let start = 0;

	while (start < shorter && before[start] === after[start]) {
		start += 1;
	}

	let same = 0;

	while (
		same < shorter - start &&
		before[before.length - 1 - same] === after[after.length - 1 - same]
	) {
		same += 1;
	}

	if (before.length + after.length - 2 * (start + same) <= COMPARED_LETTER_BY_LETTER) {
		text.update(after);
		return;
	}

	if (isInsidePair(before, start) || isInsidePair(after, start)) {
		start -= 1;
	}

	if (isInsidePair(before, before.length - same) || isInsidePair(after, after.length - same)) {
		same -= 1;
	}

	text.delete(start, before.length - same - start);
	text.insert(start, after.slice(start, after.length - same));
}

/**
 * A plugin's files, main.lua among them, in a document that merges two studios' edits and undoes only this one's.
 */
export class SharedFiles {
	private readonly undoing: UndoManager;
	private moved: number | undefined;
	private steps = 0;
	private start: VersionVector;
	private media: AddonFile[] = [];

	private constructor(
		private readonly doc: LoroDoc,
		Undoing: typeof UndoManager,
	) {
		this.start = doc.version();
		this.undoing = new Undoing(doc, {
			mergeInterval: 0,
			maxUndoSteps: MOST_COMMITS,
			onPush: () => ({ value: this.moved ?? this.steps + 1, cursors: [] }),
			onPop: (_undone, { value }) => (this.moved = Number(value)),
		});
	}

	/**
	 * Shares a plugin along with the changes that led to it, so they can still be undone.
	 * @param name The plugin's name.
	 * @param states Reads its files after every change, oldest first.
	 * @param media Its pictures and sounds after every change.
	 * @returns The shared files, holding the last state, and the depth of each state for `travel`.
	 */
	static async of(
		name: string,
		states: () => PluginFiles[],
		media: () => AddonFile[][] = () => [],
	) {
		const { LoroDoc: Doc, UndoManager: Undoing } = await loadLoro();
		const doc = new Doc();
		const [first = {}, ...later] = states();
		const [shown = [], ...shownLater] = media();

		doc.getMap(ABOUT).set(NAME, name);
		SharedFiles.put(doc, first);
		SharedFiles.putMedia(doc, shown);
		doc.commit();

		const shared = new SharedFiles(doc, Undoing);
		const depths = [
			shared.depth,
			...later.map((files, index) => {
				shared.write(files, shownLater[index]);

				return shared.depth;
			}),
		];

		return { shared, depths };
	}

	/**
	 * Takes the files another studio shares.
	 * @param bytes What it sent first.
	 * @returns The shared files.
	 */
	static async from(bytes: Uint8Array): Promise<SharedFiles> {
		const { LoroDoc: Doc, UndoManager: Undoing } = await loadLoro();
		const doc = new Doc();

		doc.import(bytes);

		return new SharedFiles(doc, Undoing);
	}

	private static textOf(doc: LoroDoc, path: string): LoroText {
		return doc.getText(textName(path));
	}

	private static put(doc: LoroDoc, files: PluginFiles) {
		const paths = doc.getMap(PATHS);

		for (const [path, text] of Object.entries(files)) {
			if (path !== MAIN_FILE && !paths.get(path)) {
				paths.set(path, true);
			}

			change(SharedFiles.textOf(doc, path), text);
		}

		for (const path of paths.keys()) {
			if (!(path in files)) {
				paths.delete(path);
				change(SharedFiles.textOf(doc, path), '');
			}
		}
	}

	private static putMedia(doc: LoroDoc, media: AddonFile[]) {
		const held = doc.getMap(MEDIA);
		const names = new Set(media.map(({ name }) => name));

		for (const { name, bytes } of media) {
			const known = held.get(name);

			if (!(known instanceof Uint8Array) || !isSameFile(known, bytes)) {
				held.set(name, bytes);
			}
		}

		for (const name of held.keys()) {
			if (!names.has(name)) {
				held.delete(name);
			}
		}
	}

	/** @returns The plugin's name in the studio that shared it, when that studio sent one. */
	get name(): string | undefined {
		const name = this.doc.getMap(ABOUT).get(NAME);

		return typeof name === 'string' && name ? name : undefined;
	}

	/** @returns How many of this studio's edits are in the files now. */
	get depth(): number {
		return this.steps;
	}

	/** @returns The files as both studios made them. */
	read(): PluginFiles {
		const others = this.doc
			.getMap(PATHS)
			.keys()
			.map((path) => [path, SharedFiles.textOf(this.doc, path).toString()]);

		return {
			...pluginFiles(Object.fromEntries(others)),
			[MAIN_FILE]: SharedFiles.textOf(this.doc, MAIN_FILE).toString(),
		};
	}

	/** @returns The pictures and sounds as both studios made them, the same objects while nothing changed them. */
	readMedia(): AddonFile[] {
		const held = this.doc.getMap(MEDIA);
		const media = pluginMedia(
			held.keys().flatMap((name) => {
				const bytes = held.get(name);

				return bytes instanceof Uint8Array ? [{ name, bytes: new Uint8Array(bytes) }] : [];
			}),
		).map(
			(file) =>
				this.media.find(
					({ name, bytes }) => name === file.name && isSameFile(bytes, file.bytes),
				) ?? file,
		);

		if (
			media.length !== this.media.length ||
			media.some((file, index) => file !== this.media[index])
		) {
			this.media = media;
		}

		return this.media;
	}

	/**
	 * Records what this studio changed.
	 * @param files The files after the change.
	 * @param media The pictures and sounds after it, unchanged by default.
	 */
	write(files: PluginFiles, media?: AddonFile[]) {
		const newMedia = media && media !== this.readMedia() ? media : undefined;

		if (isSame(files, this.read()) && !newMedia) {
			return;
		}

		this.moved = undefined;
		SharedFiles.put(this.doc, files);

		if (newMedia) {
			this.media = newMedia;
			SharedFiles.putMedia(this.doc, newMedia);
		}

		this.doc.commit();
		this.settle();
	}

	/**
	 * Undoes or redoes this studio's edits up to a point, leaving the other's in place.
	 * @param depth The `depth` to go to.
	 */
	travel(depth: number) {
		while (this.steps > depth && this.undoing.undo()) {
			this.settle();
		}

		while (this.steps < depth && this.undoing.redo()) {
			this.settle();
		}
	}

	private settle() {
		this.steps = Number(this.undoing.topUndoValue() ?? 0);
	}

	/**
	 * Merges what the other studio sent.
	 * @param bytes Its edits.
	 */
	take(bytes: Uint8Array) {
		this.doc.import(bytes);
	}

	/**
	 * The files as they are, without the edits that led to them.
	 * @returns The message a joining studio starts from.
	 */
	snapshot(): Uint8Array {
		this.start = this.doc.version();

		return this.doc.export({ mode: 'shallow-snapshot', frontiers: this.doc.frontiers() });
	}

	/** @returns Every edit since the two studios met, for one that may have missed some. */
	sinceStart(): Uint8Array {
		return this.doc.export({ mode: 'update', from: this.start });
	}

	/**
	 * Tells about every edit this studio makes, undone ones too.
	 * @param send Takes the edit as a message for the other studio.
	 * @returns Stops telling.
	 */
	onEdit(send: (bytes: Uint8Array) => void): () => void {
		return this.doc.subscribeLocalUpdates(send);
	}
}
