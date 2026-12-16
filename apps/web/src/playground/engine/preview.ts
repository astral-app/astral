import type { JsonObject, JsonValue } from '~/server/sync';
import type { CloudProfile } from '~/playground/workspace/cloud';
import type { Problem } from './tools';

import type { PreviewFile, PreviewMessage, PreviewRequest } from './preview-worker';

export type PhoenixNode = { kind: string; props: JsonObject; children: PhoenixNode[] };

export type PreviewKind = 'sheet' | 'toast' | 'insert' | 'decoration';

export type SheetTarget = { action: string } | { send: number };

export type SheetInput = { action: string; change: string };

export type PhoenixSheet = { node: PhoenixNode; actions: SheetTarget[]; inputs: SheetInput[] };

export type PhoenixFrame = [x: number, y: number, width: number, height: number];

export type PhoenixFrames = Record<string, PhoenixFrame>;

export type MeasuredPiece = [kind: 'word' | 'space' | 'break', width: number, height: number];

export type MeasuredText = { pieces: MeasuredPiece[]; line: number; indent: number };

export type WireReplay = { batches: number; tree: PhoenixNode | null };

export type WireDifference = {
	change: 'prop' | 'added' | 'removed';
	path: string;
	name?: string;
	before?: JsonValue;
	after?: JsonValue;
	nodes?: number;
};

export type WireDiff = { differences: WireDifference[]; truncated: boolean };

export type Transition = {
	label: string;
	kind: 'tap' | 'long';
	x: number;
	y: number;
	from: number;
	to: number;
};

export type CapturedScreen = { batches: number; flow: Transition[] };

export type ScreenRender = { batches: number; tree: PhoenixNode | null };

export type MirrorView = {
	me: CloudProfile | null;
	revision: number;
	channel: string;
	sent: { id: string; channel: string; content: string; reply: string | null }[];
	drafting: boolean;
	replying: string | null;
	pressed: string | null;
	now_ms: number;
	offset_minutes: number;
};

export type MirrorSummary = {
	revision: number;
	opening: string | null;
	channels: { id: string; writable: boolean }[];
	texts: Record<string, string>;
};

export type ScreenOptions = {
	through: number;
	theme: string;
	emoji: string;
	mirror?: MirrorView;
};

export type CapturedComponent = {
	name: string;
	screen: string;
	uses: number;
	nodes: number;
	kind: string;
	props: JsonObject;
	node: PhoenixNode | null;
};

export type DiscordSeed = {
	me: string;
	guild: string;
	users: number;
	messages: number;
	channels: number;
};

export type PluginFile = PreviewFile;

export type LoadedLottie = {
	id: number;
	width: number;
	height: number;
	start: number;
	end: number;
	rate: number;
};

export type LoadedPlugin = {
	id: string;
	name?: string;
	version?: string;
	enabled?: boolean;
	running?: boolean;
	failed?: boolean;
};

export type HostEvent =
	| { platform: string; arguments: JsonValue[] }
	| { log: number; category: string; message: string };

type Pumped = { updated: boolean; events: HostEvent[] };

type LoadedPlugins = Pumped & { plugins: LoadedPlugin[] };

type Pending = { resolve: (value: JsonValue) => void; reject: (error: Error) => void };

type RequestBody = PreviewRequest extends infer Each
	? Each extends PreviewRequest
		? Omit<Each, 'id'>
		: never
	: never;

const ROOT = 'astral';
const ENGINE_URL = '/playground/preview.wasm';

const pending = new Map<number, Pending>();
const screens = new Map<string, Promise<CapturedScreen>>();
const seeded = new Map<string, Promise<DiscordSeed>>();
const pluginLog = new Set<(line: string) => void>();
const hostEvents = new Set<(event: HostEvent) => void>();
const pluginUpdates = new Set<() => void>();
let nextId = 0;
let worker: Worker | undefined;
let starting: Promise<JsonValue> | undefined;

type PoolSlot = {
	worker: Worker;
	started: Promise<JsonValue>;
	screens: Map<string, Promise<JsonValue>>;
	busy: number;
};

const POOL_LIMIT = 4;
const pool: PoolSlot[] = [];

function deliver(pumped: Pumped) {
	for (const event of pumped.events) {
		for (const listener of hostEvents) {
			listener(event);
		}
	}

	if (pumped.updated) {
		for (const listener of pluginUpdates) {
			listener();
		}
	}
}

function receive(message: PreviewMessage) {
	if ('event' in message) {
		if (message.event === 'log') {
			for (const listener of pluginLog) {
				listener(message.line);
			}
		} else {
			deliver(message.pumped as Pumped);
		}

		return;
	}

	const waiting = pending.get(message.id);

	if (!waiting) {
		return;
	}

	pending.delete(message.id);

	if ('error' in message) {
		waiting.reject(new Error(message.error));
	} else {
		waiting.resolve(message.value);
	}
}

function createWorker(): Worker {
	const created = new Worker(new URL('./preview-worker.ts', import.meta.url), { type: 'module' });

	created.addEventListener('message', (event: MessageEvent<PreviewMessage>) =>
		receive(event.data),
	);

	return created;
}

function previewWorker(): Worker {
	worker ??= createWorker();

	return worker;
}

function sendTo<T>(target: Worker, body: RequestBody): Promise<T> {
	nextId += 1;

	const request = { ...body, id: nextId };

	return new Promise<T>((resolve, reject) => {
		pending.set(request.id, { resolve: (value) => resolve(value as T), reject });
		target.postMessage(request);
	});
}

function send<T>(body: RequestBody): Promise<T> {
	return sendTo<T>(previewWorker(), body);
}

function poolSize(): number {
	return Math.max(1, Math.min(POOL_LIMIT, (navigator.hardwareConcurrency || 2) - 1));
}

function idleSlot(): PoolSlot {
	if (pool.length < poolSize() && pool.every((slot) => slot.busy > 0)) {
		const created = createWorker();

		pool.push({
			worker: created,
			started: sendTo<JsonValue>(created, {
				kind: 'start',
				url: new URL(ENGINE_URL, location.origin).href,
			}),
			screens: new Map(),
			busy: 0,
		});
	}

	return pool.reduce((idlest, slot) => (slot.busy < idlest.busy ? slot : idlest));
}

function slotScreen(slot: PoolSlot, name: string): Promise<JsonValue> {
	const loaded = slot.screens.get(name);

	if (loaded) {
		return loaded;
	}

	const loading = slot.started.then(() =>
		sendTo<JsonValue>(slot.worker, {
			kind: 'screen',
			name,
			url: screenUrls.get(name) ?? `/screens/${name}.bin`,
		}),
	);

	loading.catch(() => slot.screens.delete(name));
	slot.screens.set(name, loading);

	return loading;
}

async function pooledScreenTool<T>(screen: string, name: string, input: string): Promise<T> {
	const slot = idleSlot();

	slot.busy += 1;

	try {
		await slotScreen(slot, screen);

		return await sendTo<T>(slot.worker, { kind: 'tool', name, input });
	} finally {
		slot.busy -= 1;
	}
}

function started(): Promise<JsonValue> {
	starting ??= send<JsonValue>({ kind: 'start', url: new URL(ENGINE_URL, location.origin).href });
	starting.catch(() => {
		starting = undefined;
	});

	return starting;
}

async function tool<T>(name: string, input: string): Promise<T> {
	await started();

	return send<T>({ kind: 'tool', name, input });
}

/**
 * Builds the node tree core draws for a plugin's sheet, toast, insert or decoration.
 * @param kind What the spec describes.
 * @param spec The spec table the plugin passed.
 * @returns The Phoenix node tree.
 */
export function phoenixPreview(kind: PreviewKind, spec: JsonValue): Promise<PhoenixNode> {
	return tool<PhoenixNode>('phoenix_preview', JSON.stringify({ kind, spec }));
}

export type AuditedUi = { kind: 'sheet' | 'toast'; spec: unknown };

/**
 * Checks the sheets and toasts a run opened for unlabelled press targets and low-contrast custom colours.
 * @param source The plugin source, to place each problem on the line of its action or colour.
 * @param ui The specs the run opened.
 * @returns One warning per problem.
 */
export function uiAudit(source: string, ui: AuditedUi[]): Promise<Problem[]> {
	return tool<Problem[]>('ui_audit', JSON.stringify({ source, ui }));
}

/**
 * Builds the node tree core draws for a plugin's sheet, with what each press target and input does.
 * @param spec The spec table the plugin passed.
 * @returns The tree, its press targets in id order, and its inputs in id order.
 */
export function phoenixSheet(spec: JsonValue): Promise<PhoenixSheet> {
	return tool<PhoenixSheet>('phoenix_sheet', JSON.stringify(spec));
}

/**
 * Reads the styled text of every text node, for the page to measure with its fonts.
 * @param tree The node tree.
 * @returns Each label, by child-index path.
 */
export function phoenixLabels(tree: PhoenixNode): Promise<Record<string, DrawLabel>> {
	return tool<Record<string, DrawLabel>>('phoenix_labels', JSON.stringify(tree));
}

/**
 * Lays a node tree out with Yoga, the flexbox engine Phoenix uses, inside the preview engine.
 * @param tree The node tree.
 * @param width The width it gets.
 * @param height The height it gets, or undefined to fit its content.
 * @param texts Each text node's measured pieces and line height, by child-index path.
 * @returns Each node's frame relative to its parent, by child-index path.
 */
export function phoenixLayout(
	tree: PhoenixNode,
	width: number,
	height: number | undefined,
	texts: Record<string, MeasuredText>,
): Promise<PhoenixFrames> {
	return tool<PhoenixFrames>('phoenix_layout', JSON.stringify({ tree, width, height, texts }));
}

export type DrawScroller = {
	path: string;
	parent: number | null;
	order: number;
	viewport: PhoenixFrame;
	clip: DrawClip | null;
	offset: [x: number, y: number];
	max: [x: number, y: number];
};

export type DrawTarget = {
	path: string;
	id: string | null;
	scroller: number | null;
	order: number;
	frame: PhoenixFrame;
	input: boolean;
	media: boolean;
	scrim: boolean;
	sheet: DrawSheet | null;
};

export type DrawSheet = { frame: PhoenixFrame; radii: number[]; dim: number[] | null };

export type Drawing = { shapes: DrawShape[]; scrollers: DrawScroller[]; targets: DrawTarget[] };

export type DrawRunImage = { uri: string; size: number | null; tint: number[] | null };

export type DrawRun = {
	text: string;
	color: number[] | null;
	weight: number | null;
	scale: number;
	italic: boolean;
	underline: boolean;
	strike: boolean;
	monospace: boolean;
	background: number[] | null;
	chip: { height: number | null; radius: number } | null;
	advance: number | null;
	emoji: { size: number; width: number } | null;
	image: DrawRunImage | null;
};

export type DrawCorners = [
	topLeft: number,
	topRight: number,
	bottomRight: number,
	bottomLeft: number,
];

export type DrawClip = {
	frame: PhoenixFrame;
	radii: DrawCorners;
	hole: { frame: PhoenixFrame; radius: number } | null;
};

export type DrawGradient = { angle: number; stops: { at: number; color: number[] }[] };

export type DrawLabel = {
	text: string;
	runs: DrawRun[];
	color: number[];
	size: number;
	weight: number;
	line_height: number | null;
	max_lines: number | null;
	indent: number;
	align: string;
};

export type DrawShape = {
	frame: PhoenixFrame;
	rotation: number;
	fill: number[];
	radii: DrawCorners;
	border: number;
	border_sides: [left: boolean, top: boolean, right: boolean, bottom: boolean];
	border_color: number[];
	blur: number;
	label: DrawLabel | null;
	image: string | null;
	fit: 'cover' | 'contain' | 'stretch';
	opacity: number;
	tint: number[] | null;
	gradient: DrawGradient | null;
	clip: DrawClip | null;
	scroller: number | null;
	field: string | null;
	hole: boolean;
};

/**
 * Turns a laid-out node tree into the boxes and labels a GPU paints.
 * What a scroller holds is placed in its own content space, so scrolling needs no new drawing.
 * @param tree The node tree.
 * @param frames Its frames from phoenixLayout.
 * @returns The shapes in paint order and each scroller's viewport, resting offset and range.
 */
export function phoenixDraw(tree: PhoenixNode, frames: PhoenixFrames): Promise<Drawing> {
	return tool<Drawing>('phoenix_draw', JSON.stringify({ tree, frames }));
}

function base64(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

/**
 * Parses a Lottie animation, as JSON or a dotLottie archive, in the engine, which keeps it for frame requests.
 * @param bytes The animation file's bytes.
 * @returns Its handle, natural size, frame range and frame rate.
 */
export function lottieLoad(bytes: Uint8Array): Promise<LoadedLottie> {
	return tool<LoadedLottie>('lottie_load', JSON.stringify({ bytes: base64(bytes) }));
}

/**
 * Renders one frame of a loaded Lottie animation with the same renderer as `astral render lottie`.
 * @param id The handle lottieLoad returned.
 * @param frame The frame number.
 * @param width The PNG's width in pixels.
 * @param height The PNG's height in pixels.
 * @returns The frame as base64 PNG.
 */
export function lottieFrame(
	id: number,
	frame: number,
	width: number,
	height: number,
): Promise<string> {
	return tool<string>('lottie_frame', JSON.stringify({ id, frame, width, height }));
}

/**
 * Replays a wire dump through a batch.
 * @param dump The captured dump.
 * @param through The last batch to apply.
 * @returns The tree after that batch.
 */
export function wireReplay(dump: string, through: number): Promise<WireReplay> {
	return tool<WireReplay>('wire_replay', JSON.stringify({ dump, through }));
}

/**
 * Compares two wire dumps, each replayed through a batch.
 * @param before The first dump.
 * @param beforeThrough The first dump's last batch.
 * @param after The second dump.
 * @param afterThrough The second dump's last batch.
 * @returns What changed between them.
 */
export function wireDiff(
	before: string,
	beforeThrough: number,
	after: string,
	afterThrough: number,
): Promise<WireDiff> {
	return tool<WireDiff>(
		'wire_diff',
		JSON.stringify({
			before,
			before_through: beforeThrough,
			after,
			after_through: afterThrough,
		}),
	);
}

/**
 * Loads a captured Discord screen into the preview engine once.
 * @param name The capture's name, such as `flow`.
 * @returns Its batch count and the taps that move between its states.
 */
const screenUrls = new Map<string, string>();

/**
 * Drops a loaded capture and serves the name from `url` next time, such as a file opened from a bug report.
 * @param name The capture's name.
 * @param url Where its batches load from.
 */
export function forgetScreen(name: string, url: string) {
	const previous = screenUrls.get(name);

	if (previous) {
		URL.revokeObjectURL(previous);
	}

	screens.delete(name);
	seeded.clear();
	screenUrls.set(name, url);

	for (const slot of pool) {
		slot.screens.delete(name);
	}
}

export function capturedScreen(name: string): Promise<CapturedScreen> {
	const loaded = screens.get(name);

	if (loaded) {
		return loaded;
	}

	const loading = started().then(() =>
		send<CapturedScreen>({
			kind: 'screen',
			name,
			url: screenUrls.get(name) ?? `/screens/${name}.bin`,
		}),
	);

	loading.catch(() => screens.delete(name));
	screens.set(name, loading);

	return loading;
}

/**
 * Seeds core's Discord stores from a captured screen, so plugins read real users and messages.
 * @param name The capture's name.
 * @param mirrored The batch the screen is drawn through and the server it shows, when it shows one.
 * @returns What was seeded.
 */
export function seedDiscord(
	name: string,
	mirrored?: { through: number; mirror: MirrorView },
): Promise<DiscordSeed> {
	const seed = JSON.stringify({ name, ...mirrored });
	const done = seeded.get(seed);

	if (done) {
		return done;
	}

	const seeding = tool<DiscordSeed>('discord_seed', seed);

	seeding.catch(() => seeded.delete(seed));
	seeded.clear();
	seeded.set(seed, seeding);

	return seeding;
}

/**
 * Renders a captured screen through a batch, with running plugins' changes applied.
 * @param name The capture's name.
 * @param options The batch, theme and emoji style.
 * @returns The tree to draw.
 */
export function screenRender(
	name: string,
	{ through, theme, emoji, mirror }: ScreenOptions,
): Promise<ScreenRender> {
	return tool<ScreenRender>(
		'screen_render',
		JSON.stringify({ name, through, theme, emoji, mirror }),
	);
}

/**
 * Gives the engine a snapshot of the server its screens show instead of their captured one.
 * @param snapshot The snapshot as the astral service serves it.
 * @returns The channels with messages and the one to open first.
 */
export function loadMirror(snapshot: string): Promise<MirrorSummary> {
	return tool<MirrorSummary>('mirror_load', snapshot);
}

/**
 * Lists the named Discord components a captured screen draws through a batch, one example each.
 * @param name The capture's name.
 * @param through The batch to render through.
 * @returns Each component's name, use count, real props and an example node to draw.
 */
export function screenComponents(name: string, through: number): Promise<CapturedComponent[]> {
	return pooledScreenTool<CapturedComponent[]>(
		name,
		'screen_components',
		JSON.stringify({ name, through, theme: '', emoji: '' }),
	);
}

/**
 * Starts plugins in astral's core, replacing the ones it ran before.
 * @param plugins Each plugin's files, under its folder name.
 * @returns What core loaded.
 */
export async function loadPlugins(plugins: PluginFile[]): Promise<LoadedPlugin[]> {
	await started();

	const loaded = await send<LoadedPlugins>({ kind: 'plugins', root: ROOT, files: plugins });

	deliver(loaded);

	return loaded.plugins;
}

/**
 * Listens to the lines plugins print in core.
 * @param listener Receives each line.
 * @returns A function that stops listening.
 */
export function onPluginLog(listener: (line: string) => void): () => void {
	pluginLog.add(listener);

	return () => pluginLog.delete(listener);
}

/**
 * Listens for core redrawing after a plugin changed something.
 * @param listener Called on each update.
 * @returns A function that stops listening.
 */
export function onPluginUpdate(listener: () => void): () => void {
	pluginUpdates.add(listener);

	return () => pluginUpdates.delete(listener);
}

/**
 * Listens to the platform calls and logs core makes.
 * @param listener Receives each event.
 * @returns A function that stops listening.
 */
export function onHostEvent(listener: (event: HostEvent) => void): () => void {
	hostEvents.add(listener);

	return () => hostEvents.delete(listener);
}
