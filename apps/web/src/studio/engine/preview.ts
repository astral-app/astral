import type { JsonObject, JsonValue } from '~/json';
import type { Problem } from './tools';

import { compiledEngine } from './compiled-engine';
import { type ToolName, toolText } from './pluto';
import type * as draw from './rust/layout-draw.gen';
import type * as layers from './rust/layout-layers.gen';
import type * as layout from './rust/layout.gen';
import type * as space from './rust/layout-space.gen';
import type * as studio from './rust/studio.gen';
import type * as targets from './rust/layout-targets.gen';
import type { Tools } from './rust/tools.gen';
import type { PreviewMessage, PreviewRequest } from './preview-worker';
import { screenUrl } from './screens';

export type PhoenixNode = { kind: string; props: JsonObject; children: PhoenixNode[] };

export type PreviewKind = 'sheet' | 'toast' | 'insert' | 'decoration';

export type PhoenixFrame = layout.Frame;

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

export type LoadedLottie = studio.LoadedLottie;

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

async function pooledScreenTool<Name extends ToolName>(
	screen: string,
	name: Name,
	input: Tools[Name]['input'],
): Promise<Tools[Name]['reply']> {
	const slot = idleSlot();

	slot.busy += 1;

	try {
		await slotScreen(slot, screen);

		return await sendTo(slot.worker, { kind: 'tool', name, input: toolText(input) });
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

async function tool<Name extends ToolName>(
	name: Name,
	input: Tools[Name]['input'],
): Promise<Tools[Name]['reply']> {
	await started();

	return send({ kind: 'tool', name, input: toolText(input) });
}

/**
 * A whole shader around a paint function, as the browser's WebGPU reads it.
 * @param paint The paint function.
 * @returns The WGSL.
 */
export function wholeShader(paint: string): Promise<string> {
	return tool('shader_whole', paint);
}

/**
 * Gives the numbers a shader reads in some frames of a film.
 * @param request When the film begins, its frames, the theme's colours, the speed and whether the chat is busy.
 * @returns The numbers for each frame.
 */
export function shaderInputs(
	request: Tools['shader_inputs']['input'],
): Promise<Tools['shader_inputs']['reply']> {
	return tool('shader_inputs', request);
}

/**
 * Finds where a film of a shader flashes more than three times a second.
 * @param clip Its frames, 30 a second, as small pictures of red, green and blue.
 * @returns The stretches that flash.
 */
export function shaderFlashes(
	clip: Tools['shader_flashes']['input'],
): Promise<Tools['shader_flashes']['reply']> {
	return tool('shader_flashes', clip);
}

/**
 * Builds the node tree core draws for a plugin's sheet, toast, insert or decoration.
 * @param kind What the spec describes.
 * @param spec The spec table the plugin passed.
 * @returns The Phoenix node tree.
 */
export function phoenixPreview(kind: PreviewKind, spec: JsonValue): Promise<PhoenixNode> {
	return tool('phoenix_preview', { kind, spec }) as Promise<PhoenixNode>;
}

export type AuditedUi = { kind: 'sheet' | 'toast'; spec: JsonValue };

export type SmallTarget = targets.SmallTarget;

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
	return tool('touch_targets', { tree, frames, minimum });
}

/**
 * Checks the sheets and toasts a run opened for unlabelled press targets and low-contrast custom colours.
 * @param source The plugin source, to place each problem on the line of its action or colour.
 * @param ui The specs the run opened.
 * @returns One warning per problem.
 */
export function uiAudit(source: string, ui: AuditedUi[]): Promise<Problem[]> {
	return tool('ui_audit', { source, ui });
}

/**
 * The tree as core shows it: each navigator cut to the screens it shows, hidden nodes marked and text split into runs.
 * @param tree The node tree.
 * @returns The shown tree, whose child-index paths are the ones Yoga's frames name.
 */
export function phoenixShown(tree: PhoenixNode): Promise<PhoenixNode> {
	return tool('phoenix_shown', tree) as Promise<PhoenixNode>;
}

export type PhoenixStyles = Record<string, string>;

/**
 * Turns every visible node's layout and paint props into inline CSS, the way core draws them.
 * @param tree The node tree.
 * @returns Each node's CSS declarations, by child-index path.
 */
export function phoenixStyles(tree: PhoenixNode): Promise<PhoenixStyles> {
	return tool('phoenix_styles', tree);
}

/**
 * Reads the styled text of every text node, for the page to measure with its fonts.
 * @param tree The node tree.
 * @returns Each label, by child-index path.
 */
export function phoenixLabels(tree: PhoenixNode): Promise<Record<string, DrawLabel>> {
	return tool('phoenix_labels', tree);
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
	return tool('phoenix_layout', { tree, width, height, texts, right_to_left: rightToLeft });
}

export type DrawScroller = draw.Scroller;

export type DrawTarget = draw.Target;

export type DrawSheet = draw.Sheet;

export type Drawing = draw.Drawing;

export type DrawRunImage = draw.RunImage;

export type DrawRun = draw.Run;

export type DrawCorners = DrawClip['radii'];

export type DrawClip = space.Clip;

export type DrawGradient = draw.Gradient;

export type DrawLabel = draw.Label;

export type DrawShape = draw.Shape;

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
	return tool('phoenix_draw', { tree, frames, inspected });
}

export type Waste = layers.Waste;
export type WastedShape = layers.Wasted;

export type ScreenLayers = layers.Layers;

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
	return tool('phoenix_layers', { tree, frames, offsets });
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
	return tool('lottie_load', { bytes: base64(bytes) });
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
	return tool('lottie_frame', { id, frame, width, height });
}

/**
 * Replays a wire dump through a batch.
 * @param dump The captured dump.
 * @param through The last batch to apply.
 * @returns The tree after that batch.
 */
export function wireReplay(dump: string, through: number): Promise<WireReplay> {
	return tool('wire_replay', { dump, through }) as Promise<WireReplay>;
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
	return tool('wire_diff', {
		before,
		before_through: beforeThrough,
		after,
		after_through: afterThrough,
	}) as Promise<WireDiff>;
}

/**
 * Lists the named Discord components a captured screen draws through a batch, one example each.
 * @param name The capture's name.
 * @param through The batch to render through.
 * @returns Each component's name, use count, real props and an example node to draw.
 */
export function screenComponents(name: string, through: number): Promise<CapturedComponent[]> {
	return pooledScreenTool(name, 'screen_components', { name, through }) as Promise<
		CapturedComponent[]
	>;
}
