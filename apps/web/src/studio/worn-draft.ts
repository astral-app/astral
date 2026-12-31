import type { AddonKind } from '~/addons/types';

import { cell } from './cell';
import type { ZipFile } from './export';
import { toBase64 } from './workspace/base64';
import type { BuiltAddon } from './workspace/addon-files';

export type DraftFiles = Map<string, Uint8Array<ArrayBuffer>>;
type SentPart = { path: string; start?: number; data?: string };
type Request = { files?: SentPart[]; wear?: string[]; stop?: boolean };
type Reply = { worn?: boolean; error?: string };
type Send = (body: string) => Promise<Response>;

const PART_BYTES = 1024 * 1024;
const NEWS_MS = 8000;
const SETTLE_MS = 400;
const NOT_FOUND = 404;
const BUNDLE_MANIFEST = 'manifest.toml';
const GONE = 'Lost the phone. It goes back to what it had on within half a minute.';
const TAKEN_OFF = 'The phone took your draft off and went back to what it had on.';

/**
 * Lays an addon's files out the way a bundle holds its parts, which is how the phone keeps a draft.
 * @param kind What the addon is.
 * @param built Its files as astral installs them.
 * @returns The bytes of each file by its path.
 */
export function draftFiles(kind: AddonKind, built: BuiltAddon): DraftFiles {
	const encoder = new TextEncoder();
	const pathOf = ({ name }: ZipFile) =>
		kind === 'theme' ? 'theme.toml' : kind === 'bundle' ? name : `${kind}/${name}`;

	return new Map(
		built.files
			.filter(({ name }) => kind !== 'bundle' || name !== BUNDLE_MANIFEST)
			.map((file) => [pathOf(file), file.bytes ?? encoder.encode(file.text)]),
	);
}

function kindsIn(files: DraftFiles): string[] {
	return [
		...new Set(
			[...files.keys()].map((path) => (path === 'theme.toml' ? 'theme' : path.split('/')[0])),
		),
	];
}

function isSame(first: Uint8Array | undefined, second: Uint8Array): boolean {
	return (
		first === second ||
		(first?.length === second.length && first.every((byte, index) => byte === second[index]))
	);
}

function partsOf(path: string, bytes: Uint8Array): SentPart[] {
	const count = Math.max(1, Math.ceil(bytes.length / PART_BYTES));

	return Array.from({ length: count }, (_, index) => ({
		path,
		start: index * PART_BYTES,
		data: toBase64(bytes.subarray(index * PART_BYTES, (index + 1) * PART_BYTES)),
	}));
}

/**
 * Splits what changed into requests of about a megabyte, the last of which has the phone show it.
 * @param sent What the phone has.
 * @param files What it should have.
 * @returns The requests in order, none when nothing changed.
 */
export function changesBetween(sent: DraftFiles, files: DraftFiles): Request[] {
	const changed: SentPart[] = [
		...[...sent.keys()].filter((path) => !files.has(path)).map((path) => ({ path })),
		...[...files]
			.filter(([path, bytes]) => !isSame(sent.get(path), bytes))
			.flatMap(([path, bytes]) => partsOf(path, bytes)),
	];
	const requests: Request[] = [];
	let size = 0;

	for (const part of changed) {
		const length = part.data?.length ?? 0;

		if (requests.length === 0 || size + length > PART_BYTES) {
			requests.push({ files: [] });
			size = 0;
		}

		requests.at(-1)?.files?.push(part);
		size += length;
	}

	const last = requests.at(-1);

	if (last) {
		last.wear = kindsIn(files);
	}

	return requests;
}

/** The theme, pack, shader or bundle being edited, worn on the paired phone until this ends or falls silent. */
export class WornDraft {
	readonly #on = cell(false);
	private sent: DraftFiles = new Map();
	private wanted: DraftFiles | undefined;
	private sending: Promise<void> | undefined;
	private news: ReturnType<typeof setInterval> | undefined;
	private settling: ReturnType<typeof setTimeout> | undefined;

	constructor(
		private readonly send: Send,
		private readonly tell: (problem: string) => void,
	) {}

	/** @returns True while the phone wears the draft. */
	get on(): boolean {
		return this.#on.get();
	}

	/**
	 * Has the phone wear a draft.
	 * @param files Its files.
	 */
	async start(files: DraftFiles) {
		this.sent = new Map();
		this.#on.set(true);

		if (!(await this.request({ stop: true }))) {
			return;
		}

		this.news = setInterval(() => void this.stay(), NEWS_MS);
		await this.show(files);
	}

	/**
	 * Sends what changed once the edits pause.
	 * @param read Reads the draft's files, or nothing while a phone can't use them.
	 */
	changed(read: () => Promise<DraftFiles | undefined>) {
		clearTimeout(this.settling);

		if (this.on) {
			this.settling = setTimeout(async () => {
				const files = await read();

				if (files) {
					await this.show(files);
				}
			}, SETTLE_MS);
		}
	}

	/** Takes the draft off, which brings back what the phone had on. */
	async stop() {
		if (this.on) {
			this.end();
			await this.sending;
			await this.send(JSON.stringify({ stop: true })).catch(() => undefined);
		}
	}

	private show(files: DraftFiles): Promise<void> {
		this.wanted = files;
		this.sending ??= this.catchUp().finally(() => (this.sending = undefined));

		return this.sending;
	}

	private async catchUp() {
		while (this.on && this.wanted) {
			const files = this.wanted;

			this.wanted = undefined;

			for (const request of changesBetween(this.sent, files)) {
				if (!this.on || !(await this.request(request))) {
					return;
				}
			}

			this.sent = files;
		}
	}

	private async stay() {
		if (!this.sending) {
			await this.request({});
		}
	}

	private async request(request: Request): Promise<boolean> {
		const reply = await this.ask(request);

		if (!this.on) {
			return false;
		}

		const problem =
			reply.error ??
			(reply.worn === false && (request.wear || this.sent.size > 0) ? TAKEN_OFF : undefined);

		if (problem) {
			this.end();
			this.tell(problem);
		}

		return !problem;
	}

	private async ask(request: Request): Promise<Reply> {
		try {
			const response = await this.send(JSON.stringify(request));
			const reply = (await response.json().catch(() => ({}))) as Reply;

			return response.status === NOT_FOUND
				? { error: 'Update astral on the phone to wear a draft.' }
				: response.ok
					? reply
					: { error: reply.error ?? `The phone answered ${response.status}.` };
		} catch {
			return { error: this.sent.size > 0 ? GONE : 'No phone is paired. Pair one first.' };
		}
	}

	private end() {
		clearInterval(this.news);
		clearTimeout(this.settling);
		this.wanted = undefined;
		this.#on.set(false);
	}
}
