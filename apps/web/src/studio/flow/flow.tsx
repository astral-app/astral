import './flow.css';

import { For, Match, Show, Switch, createMemo, createSignal, onSettled } from 'solid-js';

import { historyKey } from '~/studio/keys';
import type { Session } from '~/studio/session';

import {
	applyEdits,
	categoryColor,
	flowPalette,
	readFlow,
	type Edit,
	type Flow as FlowModel,
	type Lane,
	type PaletteItem,
	type Step,
} from './engine';
import {
	arranged,
	autoLayout,
	poolKey,
	relativeTo,
	remap,
	type Insertion,
	type Point,
	type Scene,
	type SceneEdge,
	type SceneNode,
} from './scene';
import { Inspector } from './inspector';
import { type Mark, lightUp, stepStory } from './way';
import { WayBar } from './way-bar';
import { PickMenu } from './pick-menu';

export type FlowProps = { session: Session };

type Menu = {
	x: number;
	y: number;
	group: string | null;
	triggers: boolean;
	insert: Insertion | null;
};
type MenuOptions = Omit<Menu, 'x' | 'y'>;
type Drag = {
	key: string;
	startX: number;
	startY: number;
	origin: Point;
	moved: boolean;
	pointer: string | null;
};
type Action = { label: string; run: () => void; danger?: boolean; shortcut?: string } | null;
type ContextMenu = { x: number; y: number; actions: Action[] };
type DropTarget = {
	insert: Insertion | null;
	edge?: string;
	node?: string;
	pool?: string;
	at: Point;
};
type Staged = { item: PaletteItem; x: number; y: number; target: DropTarget | null };
type Wire = { from: Point; to: Point };
type Read = { flow: FlowModel } | { error: string } | null;
type Geometry = { path: string; label: Point; plus: Point };
type Side = 'left' | 'right' | 'bottom';

const MIN_ZOOM = 0.4;
const MAX_ZOOM = 1.6;
const DRAG_THRESHOLD = 4;
const STAGE_PAD = 40;
const SNAP_DISTANCE = 64;
const STEP_MIME = 'application/x-astral-step';
const SLOT = /^(.*)\/statements\/(\d+)$/;

function messageOf(error: Error | string): string {
	return error instanceof Error ? error.message : error;
}

function slot(pointer: string): Insertion | null {
	const match = SLOT.exec(pointer);

	return match ? { block: match[1], index: Number(match[2]) } : null;
}

function after(step: Step): Insertion | null {
	const place = slot(step.pointer);

	return place && { block: place.block, index: place.index + 1 };
}

function anchor(node: SceneNode, side: Side): Point {
	if (side === 'bottom') {
		return { x: node.x + node.w / 2, y: node.y + node.h };
	}

	return { x: side === 'left' ? node.x : node.x + node.w, y: node.y + node.h / 2 };
}

function closestData(target: EventTarget | Element | null, name: string): string | undefined {
	const element = target instanceof Element ? target : null;
	const found = element?.closest(`[data-${name}]`);

	return found instanceof HTMLElement || found instanceof SVGElement
		? found.dataset[name]
		: undefined;
}

const EDIT_LABELS: Partial<Record<Edit['op'], string>> = {
	insert: 'Added a step',
	name: 'Renamed a value',
	remove: 'Removed a step',
	move: 'Moved a step',
	replace: 'Replaced a step',
	otherwise: 'Added an otherwise branch',
	or_if: 'Added another check',
};

function editLabel(edits: Edit[]): string {
	return EDIT_LABELS[edits[0]?.op] ?? 'Changed a step';
}

function isTyping(target: EventTarget | null): boolean {
	return (
		target instanceof HTMLInputElement ||
		target instanceof HTMLTextAreaElement ||
		target instanceof HTMLSelectElement ||
		(target instanceof HTMLElement && target.isContentEditable)
	);
}

function nodeTitle(node: SceneNode): string | undefined {
	if (node.kind === 'start') {
		return 'Start';
	}

	if (node.kind === 'end') {
		return 'End';
	}

	return node.kind === 'join' ? 'Paths join' : node.step?.title;
}

function stagedHint(staged: Staged): string {
	if (staged.item.trigger) {
		return 'Click to place the trigger';
	}

	if (staged.target?.edge) {
		return 'Insert here';
	}

	if (staged.target?.node) {
		return 'Add after this step';
	}

	return staged.target?.pool
		? 'Add to the end of this flow'
		: 'Drop on a connection, a step or a flow';
}

/**
 * The Flow editor: a plugin's triggers and steps drawn as pools and nodes, edited by dragging, menus and the inspector.
 * Every edit rewrites the Lua source through the engine, so code and flow never disagree.
 * @param props The running session.
 * @returns The editor.
 */
export function Flow(props: FlowProps) {
	const session = props.session;
	const [selected, setSelected] = createSignal<string | null>(null);
	const [menu, setMenu] = createSignal<Menu | null>(null);
	const [failure, setFailure] = createSignal<string | null>(null);
	const [zoom, setZoom] = createSignal(1);
	const [drag, setDrag] = createSignal<Drag | null>(null);
	const [live, setLive] = createSignal<Point | null>(null);
	const [hoveredEdge, setHoveredEdge] = createSignal<string | null>(null);
	const [wire, setWire] = createSignal<Wire | null>(null);
	const [context, setContext] = createSignal<ContextMenu | null>(null);
	const [panning, setPanning] = createSignal(false);
	const [staged, setStaged] = createSignal<Staged | null>(null);
	let viewport: HTMLDivElement | undefined;
	let root: HTMLDivElement | undefined;
	let clipboard: string | null = null;

	const read = createMemo<Read>(() => {
		if (!session.ready) {
			return null;
		}

		try {
			return { flow: readFlow(session.source) };
		} catch (error) {
			return { error: messageOf(error as Error) };
		}
	});

	function flow() {
		const current = read();

		return current && 'flow' in current ? current.flow : null;
	}
	function readError() {
		const current = read();

		return current && 'error' in current ? current.error : null;
	}
	const auto = createMemo(() => {
		const current = flow();

		return current ? autoLayout(current, 'Plugin') : null;
	});
	const base = createMemo(() => {
		const layout = auto();

		return layout ? arranged(layout, session.flowPositions) : null;
	});
	const scene = createMemo<Scene | null>(() => {
		const layout = auto();
		const placed = base();
		const moving = drag();
		const point = live();

		if (!layout || !placed || !moving?.moved || !point) {
			return placed;
		}

		return arranged(layout, {
			...session.flowPositions,
			[moving.key]: relativeTo(placed, moving.key, point.x, point.y),
		});
	});
	const nodes = createMemo(() => new Map(scene()?.nodes.map((node) => [node.key, node]) ?? []));
	const pools = createMemo(() => new Map(scene()?.pools.map((pool) => [pool.key, pool]) ?? []));

	const way = createMemo(() => {
		const followed = session.flowWay.followed;

		return followed?.source === session.source ? followed : null;
	});
	const lit = createMemo(() => {
		const current = flow();
		const drawn = auto();
		const followed = way();

		return current && drawn && followed ? lightUp(current, drawn, followed.walk) : null;
	});
	const triggers = createMemo(
		() =>
			auto()?.nodes.filter(
				(node) => node.kind === 'start' && lit()?.nodes.get(node.key)?.part === 'ran',
			).length ?? 0,
	);

	function mark(key: string): Mark | undefined {
		return lit()?.nodes.get(key);
	}

	function wayClass(part: string | undefined): string {
		return part ? `way-${part}` : '';
	}

	function poolClass(key: string): string {
		const start = auto()?.nodes.find((node) => node.pool === key && node.kind === 'start');

		return start ? wayClass(mark(start.key)?.part) : '';
	}

	function selectedStep() {
		const key = selected();

		return key ? (nodes().get(key)?.step ?? null) : null;
	}
	function selectedLane() {
		const key = selected();

		return key ? (pools().get(key)?.lane ?? null) : null;
	}
	const rootEnd = () =>
		flow()?.lanes.find((lane) => lane.kind === 'setup')?.branches[0]?.end ?? 0;
	const groupNames = createMemo(() =>
		session.ready ? flowPalette().map((group) => group.name) : [],
	);

	function edit(...edits: Edit[]) {
		try {
			const next = applyEdits(session.source, edits);

			setFailure(null);

			if (next !== session.source) {
				session.replaceSource(next, editLabel(edits), remap(session.flowPositions, edits));
			}
		} catch (error) {
			setFailure(messageOf(error as Error));
		}
	}

	function stagePoint(clientX: number, clientY: number): Point {
		const box = viewport?.getBoundingClientRect();

		return {
			x: (clientX - (box?.left ?? 0) + (viewport?.scrollLeft ?? 0) - STAGE_PAD) / zoom(),
			y: (clientY - (box?.top ?? 0) + (viewport?.scrollTop ?? 0) - STAGE_PAD) / zoom(),
		};
	}

	function rootPoint(clientX: number, clientY: number): Point {
		const box = root?.getBoundingClientRect();

		return { x: clientX - (box?.left ?? 0), y: clientY - (box?.top ?? 0) };
	}

	function openMenu(clientX: number, clientY: number, options: MenuOptions) {
		const point = rootPoint(clientX, clientY);
		const box = root?.getBoundingClientRect();

		setMenu({
			...options,
			x: Math.max(8, Math.min(point.x, (box?.width ?? 400) - 348)),
			y: Math.max(8, Math.min(point.y, (box?.height ?? 400) - 380)),
		});
	}

	function geometry(item: SceneEdge): Geometry | null {
		const source = nodes().get(item.from);

		if (!source) {
			return null;
		}

		if (item.kind === 'attach') {
			const pool = pools().get(item.to);

			if (!pool) {
				return null;
			}

			const start = anchor(source, 'bottom');
			const end = { x: pool.x + 28, y: pool.y };

			return {
				path: `M ${start.x} ${start.y} V ${(start.y + end.y) / 2} H ${end.x} V ${end.y}`,
				label: start,
				plus: start,
			};
		}

		const target = nodes().get(item.to);

		if (!target) {
			return null;
		}

		if (item.below !== undefined) {
			const down = anchor(source, 'bottom');
			const up = anchor(target, 'bottom');
			const level = source.y + source.h / 2 + item.below;

			return {
				path: `M ${down.x} ${down.y} V ${level - 8} Q ${down.x} ${level} ${down.x + 8} ${level} H ${up.x - 8} Q ${up.x} ${level} ${up.x} ${level - 8} V ${up.y}`,
				label: { x: down.x + 12, y: level - 6 },
				plus: { x: (down.x + up.x) / 2, y: level },
			};
		}

		const start = anchor(source, 'right');
		const end = anchor(target, 'left');
		const fromGateway = source.kind === 'router';
		const reach = Math.min(24, Math.max(12, (end.x - start.x) / 3));
		const mid = fromGateway ? start.x + reach : end.x - reach;

		if (Math.abs(start.y - end.y) < 1) {
			return {
				path: `M ${start.x} ${start.y} H ${end.x}`,
				label: { x: start.x + 6, y: start.y - 8 },
				plus: { x: (start.x + end.x) / 2, y: start.y },
			};
		}

		if (end.x <= start.x + 8) {
			const lift = Math.max(start.y, end.y) + 40;

			return {
				path: `M ${start.x} ${start.y} H ${start.x + 16} V ${lift} H ${end.x - 16} V ${end.y} H ${end.x}`,
				label: { x: start.x + 20, y: lift - 6 },
				plus: { x: (start.x + end.x) / 2, y: lift },
			};
		}

		const turn = Math.sign(end.y - start.y) * 8;
		const segment = fromGateway
			? { from: mid, to: end.x, y: end.y }
			: { from: start.x, to: mid, y: start.y };

		return {
			path: `M ${start.x} ${start.y} H ${mid - 8} Q ${mid} ${start.y} ${mid} ${start.y + turn} V ${end.y - turn} Q ${mid} ${end.y} ${mid + 8} ${end.y} H ${end.x}`,
			label: {
				x: (fromGateway ? mid : start.x) + 8,
				y: (fromGateway ? end.y : start.y) - 8,
			},
			plus: { x: (segment.from + segment.to) / 2, y: segment.y },
		};
	}

	function insideViewport(clientX: number, clientY: number): boolean {
		const box = viewport?.getBoundingClientRect();

		return Boolean(
			box &&
			clientX >= box.left &&
			clientX <= box.right &&
			clientY >= box.top &&
			clientY <= box.bottom,
		);
	}

	function nearestEdge(at: Point): SceneEdge | null {
		let best: SceneEdge | null = null;
		let distance = SNAP_DISTANCE;

		for (const item of scene()?.edges ?? []) {
			const plus = item.insert ? geometry(item)?.plus : undefined;

			if (!plus) {
				continue;
			}

			const gap = Math.hypot(plus.x - at.x, plus.y - at.y);

			if (gap < distance) {
				distance = gap;
				best = item;
			}
		}

		return best;
	}

	function laneEnd(key: string): Insertion | null {
		const branch = pools().get(key)?.lane?.branches[0];

		return branch ? { block: branch.block, index: branch.end } : null;
	}

	function dropTarget(clientX: number, clientY: number, trigger: boolean): DropTarget | null {
		if (!insideViewport(clientX, clientY)) {
			return null;
		}

		const at = stagePoint(clientX, clientY);

		if (trigger) {
			return { insert: null, at };
		}

		const element = document.elementFromPoint(clientX, clientY);
		const edgeKey = closestData(element, 'edge');
		const hit = edgeKey
			? scene()?.edges.find((item) => item.key === edgeKey && item.insert)
			: undefined;
		const snapped = hit ?? nearestEdge(at);

		if (snapped?.insert) {
			return { insert: snapped.insert, edge: snapped.key, at };
		}

		const nodeKey = closestData(element, 'node');
		const step = nodeKey ? nodes().get(nodeKey)?.step : undefined;
		const next = step ? after(step) : null;

		if (nodeKey && next) {
			return { insert: next, node: nodeKey, at };
		}

		const pool = closestData(element, 'pool');
		const end = pool ? laneEnd(pool) : null;

		if (pool && end) {
			return { insert: end, pool, at };
		}

		return { insert: null, at };
	}

	function followCursor(event: PointerEvent) {
		const current = staged();

		if (!current) {
			return;
		}

		const target = dropTarget(event.clientX, event.clientY, current.item.trigger);

		setStaged({ ...current, x: event.clientX, y: event.clientY, target });
		setHoveredEdge(target?.edge ?? null);
	}

	function unstage() {
		removeEventListener('pointermove', followCursor);
		removeEventListener('pointerdown', placeStaged, { capture: true });
		removeEventListener('contextmenu', cancelStaged, { capture: true });
		setStaged(null);
		setHoveredEdge(null);
	}

	function cancelStaged(event: Event) {
		event.preventDefault();
		event.stopPropagation();
		unstage();
	}

	function placeTrigger(item: PaletteItem, at: Point) {
		const index = rootEnd();
		const parent = pools().get(poolKey('plugin'));
		const position = {
			x: Math.max(0, at.x - (parent?.x ?? 0)),
			y: Math.max(0, at.y - (parent?.y ?? 0)),
		};

		edit({ op: 'insert', block: '', index, lua: item.lua });
		session.flowPositions = {
			...session.flowPositions,
			[poolKey(`/statements/${index}`)]: position,
		};
	}

	function placeStaged(event: PointerEvent) {
		const current = staged();

		if (!current) {
			return;
		}

		event.preventDefault();
		event.stopPropagation();

		const target =
			event.button === 0
				? dropTarget(event.clientX, event.clientY, current.item.trigger)
				: null;

		unstage();

		if (!target) {
			return;
		}

		if (current.item.trigger) {
			placeTrigger(current.item, target.at);

			return;
		}

		if (!target.insert) {
			return;
		}

		edit({
			op: 'insert',
			block: target.insert.block,
			index: target.insert.index,
			lua: current.item.lua,
		});
		setSelected(`step|${target.insert.block}/statements/${target.insert.index}`);
	}

	function stage(item: PaletteItem, clientX: number, clientY: number) {
		setSelected(null);
		setContext(null);
		setStaged({ item, x: clientX, y: clientY, target: null });
		addEventListener('pointermove', followCursor);
		addEventListener('pointerdown', placeStaged, { capture: true });
		addEventListener('contextmenu', cancelStaged, { capture: true });
	}

	function pick(item: PaletteItem) {
		const open = menu();

		if (!open) {
			return;
		}

		const box = root?.getBoundingClientRect();

		setMenu(null);

		if (open.insert && !item.trigger) {
			edit({
				op: 'insert',
				block: open.insert.block,
				index: open.insert.index,
				lua: item.lua,
			});
			setSelected(`step|${open.insert.block}/statements/${open.insert.index}`);

			return;
		}

		stage(item, open.x + (box?.left ?? 0), open.y + (box?.top ?? 0));
	}

	function edgeAt(clientX: number, clientY: number): SceneEdge | null {
		const key = closestData(document.elementFromPoint(clientX, clientY), 'edge');

		return scene()?.edges.find((item) => item.key === key) ?? null;
	}

	function moveDrag(event: PointerEvent) {
		const current = drag();

		if (!current) {
			return;
		}

		const dx = (event.clientX - current.startX) / zoom();
		const dy = (event.clientY - current.startY) / zoom();

		if (!current.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) {
			return;
		}

		if (!current.moved) {
			setDrag({ ...current, moved: true });
		}

		setLive({ x: current.origin.x + dx, y: current.origin.y + dy });

		const hovered = current.pointer ? edgeAt(event.clientX, event.clientY) : null;

		setHoveredEdge(
			hovered?.insert && hovered.from !== current.key && hovered.to !== current.key
				? hovered.key
				: null,
		);
	}

	function endDrag() {
		removeEventListener('pointermove', moveDrag);

		const finished = drag();
		const point = live();
		const target = scene()?.edges.find((item) => item.key === hoveredEdge());
		const placed = base();

		setDrag(null);
		setLive(null);
		setHoveredEdge(null);

		if (!finished) {
			return;
		}

		if (!finished.moved) {
			setSelected(finished.key);

			return;
		}

		if (finished.pointer && target?.insert) {
			edit({
				op: 'move',
				pointer: finished.pointer,
				block: target.insert.block,
				index: target.insert.index,
			});
			setSelected(null);

			return;
		}

		if (point && placed) {
			session.arrange(
				{
					...session.flowPositions,
					[finished.key]: relativeTo(placed, finished.key, point.x, point.y),
				},
				'Moved a step around',
			);
		}
	}

	function beginDrag(event: PointerEvent, key: string) {
		if (event.button !== 0) {
			return;
		}

		event.stopPropagation();

		const target = nodes().get(key) ?? pools().get(key);

		if (!target) {
			return;
		}

		setDrag({
			key,
			startX: event.clientX,
			startY: event.clientY,
			origin: { x: target.x, y: target.y },
			moved: false,
			pointer: nodes().get(key)?.step?.pointer ?? null,
		});
		addEventListener('pointermove', moveDrag);
		addEventListener('pointerup', endDrag, { once: true });
	}

	function connect(event: PointerEvent, node: SceneNode) {
		event.stopPropagation();
		event.preventDefault();

		const step = node.step;

		if (!step) {
			return;
		}

		const from = { x: node.x + node.w, y: node.y + node.h / 2 };

		function move(moved: PointerEvent) {
			setWire({ from, to: stagePoint(moved.clientX, moved.clientY) });
		}

		function up(released: PointerEvent) {
			removeEventListener('pointermove', move);

			const line = wire();
			const travelled = line
				? Math.hypot(line.to.x - line.from.x, line.to.y - line.from.y)
				: 0;
			const next = step ? after(step) : null;

			setWire(null);

			if (!step || !next) {
				return;
			}

			const targetKey = closestData(
				document.elementFromPoint(released.clientX, released.clientY),
				'node',
			);
			const target = targetKey ? nodes().get(targetKey)?.step : undefined;

			if (
				target &&
				target.pointer !== step.pointer &&
				!next.block.startsWith(`${target.pointer}/`)
			) {
				edit({ op: 'move', pointer: target.pointer, block: next.block, index: next.index });
			} else if (!target && travelled > 24) {
				openMenu(released.clientX, released.clientY, {
					group: null,
					triggers: false,
					insert: next,
				});
			}
		}

		setWire({ from, to: from });
		addEventListener('pointermove', move);
		addEventListener('pointerup', up, { once: true });
	}

	function dropOnEdge(event: DragEvent, item: SceneEdge) {
		const lua = event.dataTransfer?.getData(STEP_MIME);

		if (!lua || !item.insert) {
			return;
		}

		event.preventDefault();
		setMenu(null);
		edit({ op: 'insert', block: item.insert.block, index: item.insert.index, lua });
	}

	function copy(code: string) {
		clipboard = code;
		void navigator.clipboard?.writeText(code).catch(() => undefined);
	}

	async function clipboardCode(): Promise<string | null> {
		if (clipboard) {
			return clipboard;
		}

		try {
			const text = await navigator.clipboard.readText();

			return text.trim() ? text : null;
		} catch {
			return null;
		}
	}

	async function pasteAt(target: Insertion) {
		const code = await clipboardCode();

		if (!code) {
			return;
		}

		edit({ op: 'insert', block: target.block, index: target.index, lua: code });
		setSelected(`step|${target.block}/statements/${target.index}`);
	}

	function removeStep(step: Step) {
		edit({ op: 'remove', pointer: step.pointer });
		setSelected(null);
	}

	function duplicate(code: string, pointer: string) {
		const place = slot(pointer);

		if (place) {
			edit({ op: 'insert', block: place.block, index: place.index + 1, lua: code });
		}
	}

	function showContext(event: MouseEvent, actions: Action[]) {
		event.preventDefault();
		event.stopPropagation();
		setMenu(null);

		const point = rootPoint(event.clientX, event.clientY);
		const box = root?.getBoundingClientRect();
		const height = actions.length * 32 + 12;

		setContext({
			x: Math.max(8, Math.min(point.x, (box?.width ?? 400) - 228)),
			y: Math.max(8, Math.min(point.y, (box?.height ?? 400) - height)),
			actions,
		});
	}

	function stepActions(step: Step, key: string): Action[] {
		const next = after(step);

		return [
			{ label: 'Edit', run: () => setSelected(key) },
			null,
			{ label: 'Copy', shortcut: '⌘C', run: () => copy(step.code) },
			{
				label: 'Cut',
				shortcut: '⌘X',
				run: () => {
					copy(step.code);
					removeStep(step);
				},
			},
			{ label: 'Duplicate', shortcut: '⌘D', run: () => duplicate(step.code, step.pointer) },
			...(next
				? [{ label: 'Paste after', shortcut: '⌘V', run: () => void pasteAt(next) }]
				: []),
			null,
			{ label: 'Delete', shortcut: '⌫', danger: true, run: () => removeStep(step) },
		];
	}

	function poolActions(key: string, lane: Lane): Action[] {
		const actions: Action[] = [
			{ label: 'Edit', run: () => setSelected(key) },
			null,
			{ label: 'Copy', run: () => copy(lane.code) },
		];

		if (lane.kind !== 'setup') {
			actions.push(
				{ label: 'Duplicate', run: () => duplicate(lane.code, lane.pointer) },
				null,
				{
					label: 'Delete',
					danger: true,
					run: () => edit({ op: 'remove', pointer: lane.pointer }),
				},
			);
		}

		return actions;
	}

	function edgeActions(item: SceneEdge, event: MouseEvent): Action[] {
		const actions: Action[] = [];
		const insert = item.insert;
		const router = nodes().get(item.from)?.step;

		if (insert) {
			actions.push(
				{
					label: 'Add a step here',
					run: () =>
						openMenu(event.clientX, event.clientY, {
							group: null,
							triggers: false,
							insert,
						}),
				},
				{ label: 'Paste here', run: () => void pasteAt(insert) },
			);
		}

		if (item.label === 'Otherwise' && !insert && router) {
			actions.push({
				label: 'Add an Otherwise path',
				run: () => edit({ op: 'otherwise', pointer: router.pointer }),
			});
		}

		return actions;
	}

	function canvasActions(event: MouseEvent): Action[] {
		const target = { block: '', index: rootEnd() };

		return [
			{
				label: 'Add a trigger',
				run: () =>
					openMenu(event.clientX, event.clientY, {
						group: null,
						triggers: true,
						insert: null,
					}),
			},
			{
				label: 'Add a step',
				run: () =>
					openMenu(event.clientX, event.clientY, {
						group: null,
						triggers: false,
						insert: target,
					}),
			},
			{ label: 'Paste', run: () => void pasteAt(target) },
			null,
			{ label: 'Format', run: () => session.arrange({}, 'Lined the steps up') },
		];
	}

	function contextFor(event: MouseEvent) {
		const nodeKey = closestData(event.target, 'node');
		const step = nodeKey ? nodes().get(nodeKey)?.step : undefined;

		if (nodeKey && step) {
			showContext(event, stepActions(step, nodeKey));

			return;
		}

		const edgeKey = closestData(event.target, 'edge');
		const item = edgeKey ? scene()?.edges.find((edge) => edge.key === edgeKey) : undefined;
		const edgeMenu = item ? edgeActions(item, event) : [];

		if (edgeMenu.length > 0) {
			showContext(event, edgeMenu);

			return;
		}

		const poolName = closestData(event.target, 'pool');
		const lane = poolName ? pools().get(poolName)?.lane : undefined;

		if (poolName && lane) {
			showContext(event, poolActions(poolName, lane));

			return;
		}

		showContext(event, canvasActions(event));
	}

	function beginPan(event: PointerEvent) {
		const view = viewport;
		const onItem =
			event.target instanceof Element &&
			event.target.closest('[data-node], [data-edge], .flow-pool-head, button, .flow-error');

		if (!view || (event.button !== 0 && event.button !== 1) || (event.button === 0 && onItem)) {
			return;
		}

		event.preventDefault();
		setSelected(null);
		setContext(null);

		const startX = event.clientX;
		const startY = event.clientY;
		const left = view.scrollLeft;
		const top = view.scrollTop;

		function move(moved: PointerEvent) {
			if (!view) {
				return;
			}

			view.scrollLeft = left - (moved.clientX - startX);
			view.scrollTop = top - (moved.clientY - startY);
		}

		function up() {
			setPanning(false);
			removeEventListener('pointermove', move);
		}

		setPanning(true);
		addEventListener('pointermove', move);
		addEventListener('pointerup', up, { once: true });
	}

	function stepShortcut(event: KeyboardEvent, step: Step): boolean {
		const command = event.metaKey || event.ctrlKey;
		const key = event.key.toLowerCase();
		const next = after(step);

		if (event.key === 'Delete' || event.key === 'Backspace') {
			removeStep(step);
		} else if (command && key === 'c' && !getSelection()?.toString()) {
			copy(step.code);
		} else if (command && key === 'x') {
			copy(step.code);
			removeStep(step);
		} else if (command && key === 'd') {
			duplicate(step.code, step.pointer);
		} else if (command && key === 'v' && next) {
			void pasteAt(next);
		} else {
			return false;
		}

		return true;
	}

	function historyShortcut(event: KeyboardEvent): boolean {
		const wanted = historyKey(event);

		if (wanted) {
			session[wanted]();
		}

		return wanted !== undefined;
	}

	function keydown(event: KeyboardEvent) {
		const step = selectedStep();

		if (isTyping(event.target)) {
			return;
		}

		if (historyShortcut(event)) {
			event.preventDefault();
			setSelected(null);

			return;
		}

		if (step && stepShortcut(event, step)) {
			event.preventDefault();

			return;
		}

		if (event.key !== 'Escape') {
			return;
		}

		if (staged()) {
			unstage();
		}

		setSelected(null);
		setContext(null);
	}

	function wheel(event: WheelEvent) {
		if (!event.ctrlKey && !event.metaKey) {
			return;
		}

		event.preventDefault();
		setZoom((current) =>
			Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, current * (event.deltaY < 0 ? 1.1 : 0.9))),
		);
	}

	function runAction(action: Exclude<Action, null>) {
		setContext(null);
		action.run();
	}

	onSettled(() => {
		addEventListener('keydown', keydown);

		return () => {
			removeEventListener('keydown', keydown);
			unstage();
		};
	});

	return (
		<div class='flow' ref={(element) => (root = element)}>
			<div class='flow-toolbar' role='toolbar' aria-label='Flow tools'>
				<button
					class='flow-tool primary'
					type='button'
					onClick={(event) =>
						openMenu(event.clientX, event.clientY + 16, {
							group: null,
							triggers: true,
							insert: null,
						})
					}
				>
					+ Trigger
				</button>
				<button
					class='flow-tool'
					type='button'
					onClick={(event) =>
						openMenu(event.clientX, event.clientY + 16, {
							group: null,
							triggers: false,
							insert: null,
						})
					}
				>
					+ Step
				</button>
				<span class='flow-tool-divider' />
				<For each={groupNames()} keyed={(name) => name}>
					{(name) => (
						<button
							class='flow-tool'
							type='button'
							style={{ '--category': categoryColor(name()) }}
							onClick={(event) =>
								openMenu(event.clientX, event.clientY + 16, {
									group: name(),
									triggers: false,
									insert: null,
								})
							}
						>
							<span class='flow-tool-dot' />
							{name()}
						</button>
					)}
				</For>
				<span class='flow-tool-spacer' />
				<button
					class='flow-tool'
					type='button'
					title='Zoom out'
					onClick={() => setZoom((current) => Math.max(MIN_ZOOM, current - 0.1))}
				>
					−
				</button>
				<button
					class='flow-tool'
					type='button'
					title='Reset zoom'
					onClick={() => setZoom(1)}
				>
					{Math.round(zoom() * 100)}%
				</button>
				<button
					class='flow-tool'
					type='button'
					title='Zoom in'
					onClick={() => setZoom((current) => Math.min(MAX_ZOOM, current + 0.1))}
				>
					+
				</button>
				<button
					class='flow-tool'
					type='button'
					title='Line every step up again'
					onClick={() => session.arrange({}, 'Lined the steps up')}
				>
					Format
				</button>
			</div>
			<WayBar session={session} shown={way()} triggers={triggers()} />
			<div
				class={['flow-viewport', { panning: panning(), placing: Boolean(staged()) }]}
				ref={(element) => (viewport = element)}
				onWheel={wheel}
				onPointerDown={beginPan}
				onContextMenu={contextFor}
				role='presentation'
			>
				<Show when={readError()}>
					{(error) => (
						<p class='flow-error'>
							The code has a mistake, so the flow can't be drawn yet: {error()}. Fix
							it in the Code tab.
						</p>
					)}
				</Show>
				<Show when={failure()}>{(message) => <p class='flow-error'>{message()}</p>}</Show>
				<Show when={scene()}>
					{(current) => (
						<div
							class='flow-world'
							style={{
								width: `${current().width * zoom() + STAGE_PAD * 2}px`,
								height: `${current().height * zoom() + STAGE_PAD * 2}px`,
							}}
						>
							<div
								class={['flow-stage', { dragging: Boolean(drag()?.moved) }]}
								style={{
									transform: `translate(${STAGE_PAD}px, ${STAGE_PAD}px) scale(${zoom()})`,
								}}
							>
								<For each={current().pools} keyed={(pool) => pool.key}>
									{(pool) => (
										<section
											class={[
												'flow-pool',
												pool().kind,
												poolClass(pool().key),
												{
													root: pool().depth === 0,
													selected: selected() === pool().key,
													'drop-target':
														staged()?.target?.pool === pool().key,
													moving:
														Boolean(drag()?.moved) &&
														drag()?.key === pool().key,
												},
											]}
											data-pool={pool().key}
											style={{
												left: `${pool().x}px`,
												top: `${pool().y}px`,
												width: `${pool().w}px`,
												height: `${pool().h}px`,
											}}
										>
											<header
												class='flow-pool-head'
												role='presentation'
												onPointerDown={(event) =>
													beginDrag(event, pool().key)
												}
											>
												<span class='flow-pool-title'>{pool().title}</span>
												<Show when={pool().subtitle}>
													<span class='flow-pool-subtitle'>
														{pool().subtitle}
													</span>
												</Show>
											</header>
										</section>
									)}
								</For>
								<svg
									class='flow-edges'
									width={current().width + 200}
									height={current().height + 200}
									aria-hidden='true'
								>
									<defs>
										<marker
											id='flow-arrowhead'
											viewBox='0 0 10 10'
											refX='9'
											refY='5'
											markerWidth='7'
											markerHeight='7'
											orient='auto-start-reverse'
										>
											<path d='M 0 0 L 10 5 L 0 10 z' />
										</marker>
									</defs>
									<For each={current().edges} keyed={(item) => item.key}>
										{(item) => (
											<Show when={geometry(item())}>
												{(shape) => (
													<g
														class={[
															'flow-edge',
															item().kind,
															wayClass(
																lit()?.edges.get(item().key),
															),
															{
																hovered:
																	hoveredEdge() === item().key,
															},
														]}
													>
														<path
															class='flow-edge-line'
															d={shape().path}
															marker-end={
																item().kind === 'sequence'
																	? 'url(#flow-arrowhead)'
																	: undefined
															}
														/>
														<path
															class='flow-edge-hit'
															role='presentation'
															d={shape().path}
															data-edge={item().key}
															onDragOver={(event) =>
																item().insert &&
																event.preventDefault()
															}
															onDrop={(event) =>
																dropOnEdge(event, item())
															}
														/>
														<Show when={item().label}>
															<text
																class='flow-edge-label'
																x={shape().label.x}
																y={shape().label.y}
															>
																{item().label}
															</text>
														</Show>
													</g>
												)}
											</Show>
										)}
									</For>
									<Show when={wire()}>
										{(line) => (
											<path
												class='flow-wire'
												d={`M ${line().from.x} ${line().from.y} C ${line().from.x + 60} ${line().from.y}, ${line().to.x - 60} ${line().to.y}, ${line().to.x} ${line().to.y}`}
											/>
										)}
									</Show>
								</svg>
								<For each={current().edges} keyed={(item) => item.key}>
									{(item) => (
										<Show when={item().insert && geometry(item())}>
											{(shape) => (
												<button
													class={[
														'flow-edge-plus',
														{ hovered: hoveredEdge() === item().key },
													]}
													data-edge={item().key}
													type='button'
													title='Add a step here'
													style={{
														left: `${shape().plus.x}px`,
														top: `${shape().plus.y}px`,
													}}
													onPointerDown={(event) =>
														event.stopPropagation()
													}
													onClick={(event) =>
														openMenu(event.clientX, event.clientY, {
															group: null,
															triggers: false,
															insert: item().insert,
														})
													}
												>
													+
												</button>
											)}
										</Show>
									)}
								</For>
								<For each={current().nodes} keyed={(node) => node.key}>
									{(node) => (
										<div
											class={[
												'flow-node',
												node().kind,
												wayClass(mark(node().key)?.part),
												{
													selected: selected() === node().key,
													'drop-target':
														staged()?.target?.node === node().key,
													moving:
														Boolean(drag()?.moved) &&
														drag()?.key === node().key,
												},
											]}
											data-node={node().key}
											role='button'
											tabindex='0'
											title={nodeTitle(node())}
											style={{
												left: `${node().x}px`,
												top: `${node().y}px`,
												width: `${node().w}px`,
												height: `${node().h}px`,
												'--category': node().step
													? categoryColor(node().step?.category ?? '')
													: undefined,
											}}
											onPointerDown={(event) => beginDrag(event, node().key)}
											onKeyDown={(event) =>
												event.key === 'Enter' && setSelected(node().key)
											}
										>
											<Switch>
												<Match when={node().kind === 'step' && node().step}>
													{(step) => (
														<>
															<span class='flow-node-category'>
																{step().category}
															</span>
															<span class='flow-node-title'>
																{step().title}
															</span>
															<Show when={step().summary}>
																<span class='flow-node-summary'>
																	{step().summary}
																</span>
															</Show>
															<span
																class='flow-handle'
																role='presentation'
																title='Drag onto a step to run it next, or into space to add one'
																onPointerDown={(event) =>
																	connect(event, node())
																}
															/>
														</>
													)}
												</Match>
												<Match when={node().kind === 'router'}>
													<span class='flow-gateway-mark'>×</span>
												</Match>
												<Match when={node().kind === 'join'}>
													<span class='flow-gateway-mark'>+</span>
												</Match>
											</Switch>
											<Show when={mark(node().key)?.notes.length}>
												<span class='flow-way-note'>
													<For each={mark(node().key)?.notes ?? []}>
														{(note) => <span title={note}>{note}</span>}
													</For>
												</span>
											</Show>
										</div>
									)}
								</For>
							</div>
						</div>
					)}
				</Show>
			</div>
			<Show when={selectedStep() || selectedLane()}>
				<div class='flow-drawer' role='region' aria-label='Properties'>
					<button
						class='flow-drawer-close'
						type='button'
						title='Close'
						onClick={() => setSelected(null)}
					>
						×
					</button>
					<Show when={way()}>
						{(followed) => (
							<Show when={selectedStep()}>
								{(step) => (
									<div class='flow-way-story'>
										<strong>At this moment</strong>
										<For each={stepStory(step(), followed().walk)}>
											{(sentence) => <p>{sentence}</p>}
										</For>
									</div>
								)}
							</Show>
						)}
					</Show>
					<Inspector
						step={selectedStep()}
						lane={selectedLane()}
						edit={edit}
						close={() => setSelected(null)}
					/>
				</div>
			</Show>
			<Show when={context()}>
				{(open) => (
					<>
						<div
							class='flow-menu-backdrop'
							role='presentation'
							onPointerDown={() => setContext(null)}
							onContextMenu={(event) => {
								event.preventDefault();
								setContext(null);
							}}
						/>
						<div
							class='flow-context'
							role='menu'
							style={{ left: `${open().x}px`, top: `${open().y}px` }}
						>
							<For each={open().actions} keyed={false}>
								{(action) => (
									<Show
										when={action()}
										fallback={<hr class='flow-context-divider' />}
									>
										{(item) => (
											<button
												class={[
													'flow-context-item',
													{ danger: item().danger },
												]}
												type='button'
												role='menuitem'
												onClick={() => runAction(item())}
											>
												<span>{item().label}</span>
												<Show when={item().shortcut}>
													<kbd>{item().shortcut}</kbd>
												</Show>
											</button>
										)}
									</Show>
								)}
							</For>
						</div>
					</>
				)}
			</Show>
			<Show when={staged()}>
				{(current) => (
					<div
						class={[
							'flow-ghost',
							{
								ready: current().item.trigger
									? Boolean(current().target)
									: Boolean(current().target?.insert),
							},
						]}
						style={{ left: `${current().x}px`, top: `${current().y}px` }}
						aria-hidden='true'
					>
						<span class='flow-ghost-title'>{current().item.title}</span>
						<span class='flow-ghost-hint'>{stagedHint(current())}</span>
					</div>
				)}
			</Show>
			<Show when={menu()}>
				{(open) => (
					<PickMenu
						x={open().x}
						y={open().y}
						group={open().group}
						triggers={open().triggers}
						pick={pick}
						close={() => setMenu(null)}
					/>
				)}
			</Show>
		</div>
	);
}
