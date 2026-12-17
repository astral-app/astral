import type { Branch, Edit, Flow, Lane, Step } from './engine';

export type Point = { x: number; y: number };
export type Positions = Record<string, Point>;

export type NodeKind = 'start' | 'end' | 'step' | 'router' | 'join';
export type PoolKind = 'process' | 'trigger' | 'reusable' | 'callback';

export type SceneNode = {
	key: string;
	kind: NodeKind;
	pool: string;
	x: number;
	y: number;
	w: number;
	h: number;
	step?: Step;
	title?: string;
};
export type ScenePool = {
	key: string;
	kind: PoolKind;
	title: string;
	subtitle: string;
	pool: string | null;
	x: number;
	y: number;
	w: number;
	h: number;
	lane?: Lane;
	owner?: string;
	depth: number;
};
export type Insertion = { block: string; index: number };
export type SceneEdge = {
	key: string;
	from: string;
	to: string;
	label: string;
	kind: 'sequence' | 'attach';
	insert: Insertion | null;
	below?: number;
};
export type Scene = {
	nodes: SceneNode[];
	pools: ScenePool[];
	edges: SceneEdge[];
	width: number;
	height: number;
};

export const STEP_W = 176;
export const STEP_H = 60;
export const EVENT = 30;
export const GATEWAY = 42;
const GAP = 56;
const BRANCH_GAP = 28;
const POOL_PAD = 26;
const POOL_HEADER = 30;
const CALLBACK_GAP = 34;
const POOL_STACK = 36;

type Draft = { nodes: SceneNode[]; pools: ScenePool[]; edges: SceneEdge[] };
type Extent = { last: string; right: number; top: number; bottom: number };

const empty = (): Draft => ({ nodes: [], pools: [], edges: [] });

/**
 * Names a step node by its pointer.
 * @param pointer The step pointer.
 * @returns The scene key.
 */
export const stepKey = (pointer: string) => `step|${pointer}`;
/**
 * Names a pool by its path.
 * @param path The pool path.
 * @returns The scene key.
 */
export const poolKey = (path: string) => `pool|${path}`;
const startKey = (block: string) => `start|${block}`;
const endKey = (block: string) => `end|${block}`;
const joinKey = (pointer: string) => `join|${pointer}`;

/**
 * Reads the pointer or path a scene key names.
 * @param key The scene key.
 * @returns The pointer or path.
 */
export function pathOf(key: string): string {
	return key.slice(key.indexOf('|') + 1);
}

function edge(
	draft: Draft,
	from: string,
	to: string,
	label: string,
	insert: Insertion | null,
	kind: SceneEdge['kind'] = 'sequence',
	below?: number,
) {
	draft.edges.push({
		key: `${from}>${to}${below === undefined ? '' : `@${label}`}`,
		from,
		to,
		label,
		kind,
		insert,
		below,
	});
}

function merge(into: Draft, from: Draft, dx: number, dy: number) {
	for (const node of from.nodes) into.nodes.push({ ...node, x: node.x + dx, y: node.y + dy });

	for (const pool of from.pools) into.pools.push({ ...pool, x: pool.x + dx, y: pool.y + dy });

	into.edges.push(...from.edges);
}

function branchLabel(branch: Branch): string {
	return [branch.label, branch.condition?.text].filter(Boolean).join(': ');
}

function sequence(
	draft: Draft,
	steps: Step[],
	block: string,
	end: number,
	previous: string,
	label: string,
	x: number,
	pool: string,
	depth: number,
): Extent {
	let last = previous;
	let pending = label;
	let cursor = x;
	let top = -STEP_H / 2;
	let bottom = STEP_H / 2;

	for (const step of steps) {
		const insert = { block, index: step.index };

		if (step.kind === 'router') {
			const router = step.pointer;

			draft.nodes.push({
				key: stepKey(router),
				kind: 'router',
				pool,
				x: cursor,
				y: -GATEWAY / 2,
				w: GATEWAY,
				h: GATEWAY,
				step,
			});
			edge(draft, last, stepKey(router), pending, insert);
			pending = '';
			const branchX = cursor + GATEWAY + GAP;
			let offset = 0;
			let widest = 0;
			const exits: { last: string; branch: Branch }[] = [];

			for (const [index, branch] of step.branches.entries()) {
				const part = empty();
				const extent = sequence(
					part,
					branch.steps,
					branch.block,
					branch.end,
					stepKey(router),
					branchLabel(branch),
					0,
					pool,
					depth,
				);
				const dy = index === 0 ? 0 : offset - extent.top;

				merge(draft, part, branchX, dy);
				offset = dy + extent.bottom + BRANCH_GAP;
				widest = Math.max(widest, extent.right);
				top = Math.min(top, extent.top + dy);
				bottom = Math.max(bottom, extent.bottom + dy);
				exits.push({ last: extent.last, branch });
			}

			const join = joinKey(router);
			const joinX = branchX + widest + (widest > 0 ? GAP : 0);

			draft.nodes.push({
				key: join,
				kind: 'join',
				pool,
				x: joinX,
				y: -GATEWAY / 2,
				w: GATEWAY,
				h: GATEWAY,
			});
			let detour = bottom + BRANCH_GAP;

			function below() {
				const at = detour;

				detour += BRANCH_GAP;
				bottom = Math.max(bottom, at + 8);

				return at;
			}

			for (const [index, exit] of exits.entries()) {
				const direct = exit.last === stepKey(router);
				const insert = { block: exit.branch.block, index: exit.branch.end };

				if (direct && index > 0) {
					edge(
						draft,
						exit.last,
						join,
						branchLabel(exit.branch),
						insert,
						'sequence',
						below(),
					);
				} else {
					edge(draft, exit.last, join, direct ? branchLabel(exit.branch) : '', insert);
				}
			}

			if (!step.branches.some((branch) => branch.label === 'Otherwise')) {
				edge(draft, stepKey(router), join, 'Otherwise', null, 'sequence', below());
			}

			last = join;
			cursor = joinX + GATEWAY + GAP;
			continue;
		}

		const key = stepKey(step.pointer);

		draft.nodes.push({
			key,
			kind: 'step',
			pool,
			x: cursor,
			y: -STEP_H / 2,
			w: STEP_W,
			h: STEP_H,
			step,
		});
		edge(draft, last, key, pending, insert);
		pending = '';
		let used = STEP_W;
		let below = STEP_H / 2 + CALLBACK_GAP;

		for (const branch of step.branches) {
			const part = empty();
			const box = process(
				part,
				branch,
				`${branch.label || step.title}`,
				branch.inputs.length > 0
					? `gets ${branch.inputs.map((input) => input.label).join(', ')}`
					: '',
				'callback',
				pool,
				depth + 1,
				key,
			);

			merge(draft, part, cursor, below);
			edge(draft, key, box.key, '', null, 'attach');
			used = Math.max(used, box.w);
			below += box.h + BRANCH_GAP;
		}

		bottom = Math.max(bottom, below - (step.branches.length > 0 ? BRANCH_GAP : CALLBACK_GAP));
		last = key;
		cursor += used + GAP;
	}

	return { last, right: cursor - GAP - x, top, bottom };
}

function process(
	draft: Draft,
	branch: Branch,
	title: string,
	subtitle: string,
	kind: PoolKind,
	parent: string | null,
	depth: number,
	owner?: string,
	lane?: Lane,
): ScenePool {
	const key = poolKey(lane ? lane.pointer || 'setup' : branch.block);
	const part = empty();
	const start = startKey(branch.block);

	part.nodes.push({
		key: start,
		kind: 'start',
		pool: key,
		x: 0,
		y: -EVENT / 2,
		w: EVENT,
		h: EVENT,
	});
	const extent = sequence(
		part,
		branch.steps,
		branch.block,
		branch.end,
		start,
		'',
		EVENT + GAP,
		key,
		depth,
	);
	const finish = endKey(branch.block);
	const finishX = EVENT + GAP + extent.right + (branch.steps.length > 0 ? GAP : 0);

	part.nodes.push({
		key: finish,
		kind: 'end',
		pool: key,
		x: finishX,
		y: -EVENT / 2,
		w: EVENT,
		h: EVENT,
	});
	edge(part, extent.last, finish, '', { block: branch.block, index: branch.end });
	const top = Math.min(extent.top, -EVENT / 2);
	const pool: ScenePool = {
		key,
		kind,
		title,
		subtitle,
		pool: parent,
		x: 0,
		y: 0,
		w: finishX + EVENT + POOL_PAD * 2,
		h: extent.bottom - top + POOL_PAD * 2 + POOL_HEADER,
		lane,
		owner,
		depth,
	};

	draft.pools.push(pool);
	merge(draft, part, POOL_PAD, POOL_HEADER + POOL_PAD - top);

	return pool;
}

type LaneTitle = { title: string; subtitle: string };

function laneTitle(lane: Lane): LaneTitle {
	const inputs = lane.branches.flatMap((branch) => branch.inputs.map((input) => input.label));
	const subtitle = [
		lane.saved_as ? `kept as ${lane.saved_as}` : '',
		inputs.length > 0 ? `gets ${inputs.join(', ')}` : '',
	]
		.filter(Boolean)
		.join(' · ');

	return { title: lane.title, subtitle };
}

const ROOT = poolKey('plugin');

/**
 * Lays a flow out left to right, one pool per lane.
 * @param flow The flow to draw.
 * @param name The plugin name, shown on the outer pool.
 * @returns The scene.
 */
export function autoLayout(flow: Flow, name: string): Scene {
	const draft = empty();
	const lanes = flow.lanes;
	const setup = lanes.find((lane) => lane.kind === 'setup');
	const children = empty();
	let y = POOL_HEADER + POOL_PAD;
	let width = 0;

	function place(lane: Lane, kind: PoolKind) {
		for (const branch of lane.branches.length > 0 ? lane.branches : []) {
			const part = empty();
			const { title, subtitle } = laneTitle(lane);
			const box = process(part, branch, title, subtitle, kind, ROOT, 1, undefined, lane);

			merge(children, part, POOL_PAD, y);
			y += box.h + POOL_STACK;
			width = Math.max(width, box.w);
		}
	}

	if (setup) {
		place(setup, 'process');
	}

	for (const lane of lanes)
		if (lane.kind === 'trigger') {
			place(lane, 'trigger');
		}

	for (const lane of lanes)
		if (lane.kind === 'reusable') {
			place(lane, 'reusable');
		}

	draft.pools.push({
		key: ROOT,
		kind: 'process',
		title: name,
		subtitle: '',
		pool: null,
		x: 0,
		y: 0,
		w: width + POOL_PAD * 2,
		h: y - POOL_STACK + POOL_PAD,
		depth: 0,
	});
	merge(draft, children, 0, 0);

	return { ...draft, width: width + POOL_PAD * 2, height: y };
}

/**
 * Applies the positions the user dragged nodes to.
 * @param auto The automatic layout.
 * @param positions The saved positions, relative to each parent pool.
 * @returns The scene with those positions.
 */
export function arranged(auto: Scene, positions: Positions): Scene {
	const autoPools = new Map(auto.pools.map((pool) => [pool.key, pool]));

	function relative(key: string, x: number, y: number, parent: string | null): Point {
		if (positions[key]) {
			return positions[key];
		}

		const owner = parent ? autoPools.get(parent) : undefined;

		return owner ? { x: x - owner.x, y: y - owner.y } : { x, y };
	}
	const pools = auto.pools.map((pool) => ({
		...pool,
		...relative(pool.key, pool.x, pool.y, pool.pool),
	}));
	const nodes = auto.nodes.map((node) => ({
		...node,
		...relative(node.key, node.x, node.y, node.pool),
	}));
	const byDepth = [...pools].sort((left, right) => right.depth - left.depth);

	for (const pool of byDepth) {
		const stacked = pools
			.filter((child) => child.pool === pool.key && !positions[child.key])
			.sort(
				(left, right) =>
					(autoPools.get(left.key)?.y ?? 0) - (autoPools.get(right.key)?.y ?? 0),
			);
		let floor = -Infinity;

		for (const child of stacked) {
			if (child.y < floor) {
				child.y = floor;
			}

			floor = child.y + child.h + POOL_STACK;
		}

		const inside = [
			...nodes.filter((node) => node.pool === pool.key),
			...pools.filter((child) => child.pool === pool.key),
		];

		pool.w = Math.max(pool.w, ...inside.map((item) => item.x + item.w + POOL_PAD));
		pool.h = Math.max(pool.h, ...inside.map((item) => item.y + item.h + POOL_PAD));
	}

	const placed = new Map<string, Point>();

	for (const pool of [...pools].sort((left, right) => left.depth - right.depth)) {
		const parent = pool.pool ? placed.get(pool.pool) : undefined;

		pool.x += parent?.x ?? 0;
		pool.y += parent?.y ?? 0;
		placed.set(pool.key, { x: pool.x, y: pool.y });
	}

	for (const node of nodes) {
		const parent = placed.get(node.pool);

		node.x += parent?.x ?? 0;
		node.y += parent?.y ?? 0;
	}

	const ordered = pools.sort((left, right) => left.depth - right.depth);
	const width = Math.max(
		0,
		...ordered.map((pool) => pool.x + pool.w),
		...nodes.map((node) => node.x + node.w),
	);
	const height = Math.max(
		0,
		...ordered.map((pool) => pool.y + pool.h),
		...nodes.map((node) => node.y + node.h),
	);

	return { nodes, pools: ordered, edges: auto.edges, width, height };
}

/**
 * Converts a canvas point into a position relative to the item's pool.
 * @param scene The current scene.
 * @param key The dragged item.
 * @param x The canvas x.
 * @param y The canvas y.
 * @returns The position to save.
 */
export function relativeTo(scene: Scene, key: string, x: number, y: number): Point {
	const node = scene.nodes.find((item) => item.key === key);
	const pool = scene.pools.find((item) => item.key === key);
	const parentKey = node?.pool ?? pool?.pool ?? null;
	const parent = parentKey ? scene.pools.find((item) => item.key === parentKey) : undefined;

	return { x: Math.max(0, x - (parent?.x ?? 0)), y: Math.max(POOL_HEADER, y - (parent?.y ?? 0)) };
}

function shiftPath(path: string, block: string, index: number, delta: number): string {
	const prefix = `${block}/statements/`;

	if (!path.startsWith(prefix)) {
		return path;
	}

	const rest = path.slice(prefix.length);
	const match = rest.match(/^(\d+)(.*)$/);

	if (!match) {
		return path;
	}

	const position = Number(match[1]);

	return position >= index ? `${prefix}${position + delta}${match[2]}` : path;
}

type BlockPosition = { block: string; index: number };

function blockOf(pointer: string): BlockPosition {
	const match = pointer.match(/^(.*)\/statements\/(\d+)$/);

	return match ? { block: match[1], index: Number(match[2]) } : { block: '', index: 0 };
}

function rekey(positions: Positions, change: (path: string) => string | null): Positions {
	const next: Positions = {};

	for (const [key, point] of Object.entries(positions)) {
		const kind = key.slice(0, key.indexOf('|'));
		const path = change(pathOf(key));

		if (path !== null) {
			next[`${kind}|${path}`] = point;
		}
	}

	return next;
}

function removed(positions: Positions, pointer: string): Positions {
	const { block, index } = blockOf(pointer);

	return rekey(positions, (path) =>
		path === pointer || path.startsWith(`${pointer}/`)
			? null
			: shiftPath(path, block, index + 1, -1),
	);
}

/**
 * Moves saved positions along with steps that edits inserted, removed or moved.
 * @param positions The saved positions.
 * @param edits The edits applied.
 * @returns The positions under the new pointers.
 */
export function remap(positions: Positions, edits: Edit[]): Positions {
	let next = positions;

	for (const change of edits) {
		if (change.op === 'insert') {
			next = rekey(next, (path) => shiftPath(path, change.block, change.index, 1));
		} else if (change.op === 'remove') {
			next = removed(next, change.pointer);
		} else if (change.op === 'move') {
			const from = blockOf(change.pointer);
			const block = shiftPath(change.block, from.block, from.index + 1, -1);
			const index =
				block === from.block && change.index > from.index ? change.index - 1 : change.index;

			next = rekey(removed(next, change.pointer), (path) => shiftPath(path, block, index, 1));
		}
	}

	return next;
}
