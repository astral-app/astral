import type { JsonObject, JsonValue } from '~/json';
import type { Problem } from './tools';

import { compiledEngine } from './compiled-engine';
import type { PreviewMessage, PreviewRequest } from './preview-worker';
import { screenUrl } from './screens';

export type PhoenixNode = { kind: string; props: JsonObject; children: PhoenixNode[] };

export type PreviewKind = 'sheet' | 'toast' | 'insert' | 'decoration';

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

export type CapturedComponent = {
	name: string;
	screen: string;
	uses: number;
	nodes: number;
	kind: string;
	props: JsonObject;
	node: PhoenixNode | null;
};

export type LoadedLottie = {
	id: number;
	width: number;
	height: number;
	start: number;
	end: number;
	rate: number;
};

type Pending = { resolve: (value: JsonValue) => void; reject: (error: Error) => void };

type RequestBody = PreviewRequest extends infer Each
	? Each extends PreviewRequest
		? Omit<Each, 'id'>
		: never
	: never;

const pending = new Map<number, Pending>();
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

function receive(message: PreviewMessage) {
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

async function startEngine(target: Worker): Promise<JsonValue> {
	const { module } = await compiledEngine();

	return sendTo<JsonValue>(target, { kind: 'start', module });
}

function idleSlot(): PoolSlot {
	if (pool.length < poolSize() && pool.every((slot) => slot.busy > 0)) {
		const created = createWorker();

		pool.push({
			worker: created,
			started: startEngine(created),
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
			url: screenUrl(name),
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
	starting ??= startEngine(previewWorker());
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

export type SmallTarget = { path: string; label: string; width: number; height: number };

/**
 * The tappable nodes on a laid-out screen smaller than a finger needs.
 * @param tree The screen's tree.
 * @param frames Its frames, by child-index path.
 * @param minimum The smallest side allowed: 44 on iOS, 48 on Android.
 * @returns The buttons that are too small.
 */
export function touchTargets(
	tree: PhoenixNode,
	frames: PhoenixFrames,
	minimum: number,
): Promise<SmallTarget[]> {
	return tool<SmallTarget[]>('touch_targets', JSON.stringify({ tree, frames, minimum }));
}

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
 * The tree as core shows it: each navigator cut to the screens it shows, hidden nodes marked and text split into runs.
 * @param tree The node tree.
 * @returns The shown tree, whose child-index paths are the ones Yoga's frames name.
 */
export function phoenixShown(tree: PhoenixNode): Promise<PhoenixNode> {
	return tool<PhoenixNode>('phoenix_shown', JSON.stringify(tree));
}

export type PhoenixStyles = Record<string, string>;

/**
 * Turns every visible node's layout and paint props into inline CSS, the way core draws them.
 * @param tree The node tree.
 * @returns Each node's CSS declarations, by child-index path.
 */
export function phoenixStyles(tree: PhoenixNode): Promise<PhoenixStyles> {
	return tool<PhoenixStyles>('phoenix_styles', JSON.stringify(tree));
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
 * @param rightToLeft Whether rows run right to left, as in a right-to-left language.
 * @returns Each node's frame relative to its parent, by child-index path.
 */
export function phoenixLayout(
	tree: PhoenixNode,
	width: number,
	height: number | undefined,
	texts: Record<string, MeasuredText>,
	rightToLeft = false,
): Promise<PhoenixFrames> {
	return tool<PhoenixFrames>(
		'phoenix_layout',
		JSON.stringify({ tree, width, height, texts, right_to_left: rightToLeft }),
	);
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
 * @param inspected Whether every node can be pointed at, not only what can be touched.
 * @returns The shapes in paint order and each scroller's viewport, resting offset and range.
 */
export function phoenixDraw(
	tree: PhoenixNode,
	frames: PhoenixFrames,
	inspected = false,
): Promise<Drawing> {
	return tool<Drawing>('phoenix_draw', JSON.stringify({ tree, frames, inspected }));
}

export type Waste =
	| { kind: 'covered'; by: number }
	| { kind: 'clipped' }
	| { kind: 'off_screen' }
	| { kind: 'clear' };

export type WastedShape = { shape: number; path: string; frame: PhoenixFrame; why: Waste };

export type ScreenLayers = {
	planes: number[][];
	paths: string[];
	wasted: WastedShape[];
	overdraw: number;
	heat: { cell: number; columns: number; paints: number[] };
};

/**
 * Sorts a drawing's shapes into planes that overlap and finds the ones nobody sees.
 * @param tree The node tree.
 * @param frames Its frames from phoenixLayout.
 * @param offsets How far each scroller of the drawing is scrolled.
 * @returns The planes from the bottom up, the wasted shapes and how often each place is painted.
 */
export function phoenixLayers(
	tree: PhoenixNode,
	frames: PhoenixFrames,
	offsets: [x: number, y: number][],
): Promise<ScreenLayers> {
	return tool<ScreenLayers>('phoenix_layers', JSON.stringify({ tree, frames, offsets }));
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
 * Lists the named Discord components a captured screen draws through a batch, one example each.
 * @param name The capture's name.
 * @param through The batch to render through.
 * @returns Each component's name, use count, real props and an example node to draw.
 */
export function screenComponents(name: string, through: number): Promise<CapturedComponent[]> {
	return pooledScreenTool<CapturedComponent[]>(
		name,
		'screen_components',
		JSON.stringify({ name, through }),
	);
}
