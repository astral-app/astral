import { cell } from '~/studio/cell';
import type * as rust from '~/studio/engine/rust/phone-walk.gen';

import type { Branch, Flow, Step } from './engine';
import type { Scene, SceneEdge } from './scene';
import { stepKey } from './scene';

/** What ran in main.lua when something happened. */
export type Walk = rust.Walk;

type Checked = rust.Checked;

/** How a node or connection took part: it ran, it was turned away by a condition, or nothing came by. */
export type Part = 'ran' | 'skipped' | 'idle';

/** What Flow writes beside a step. */
export type Mark = { part: Part; notes: string[] };

/** Every node's mark and every connection's part, by scene key. */
export type Lit = { nodes: Map<string, Mark>; edges: Map<string, Part> };

/** The moment Flow shows, and what is known about it. */
export type Followed = { moment: number; source: string; missed: string[]; walk: Walk };

type Answer = { walk: Walk; missed: string[] };

const MOST_VALUES = 2;
const OTHERWISE = 'Otherwise';

/**
 * Says how a condition went and with which values.
 * @param check The condition.
 * @returns A short sentence.
 */
export function checkText(check: Checked): string {
	const times = check.yes + check.no;
	const counted = check.yes > 0 && check.no > 0 ? `yes ${check.yes}×, no ${check.no}×` : '';
	const outcome = counted || `${check.yes > 0 ? 'yes' : 'no'}${times > 1 ? ` ${times}×` : ''}`;
	const values =
		check.compared.length > 0
			? check.compared.map(({ left, right }) => `${left} and ${right}`).join('; ')
			: check.value;

	return values ? `${outcome}: ${values}` : outcome;
}

function branchPart(step: Step, index: number, checks: Map<number, Checked>): Part {
	const own = checks.get(step.checks[index]);

	if (own) {
		return own.yes > 0 ? 'ran' : 'skipped';
	}

	const last = checks.get(step.checks[step.checks.length - 1]);

	return step.branches[index]?.label === OTHERWISE && last && last.no > 0 ? 'ran' : 'skipped';
}

function endsHere(steps: Step[], runs: Map<number, number>, checks: Map<number, Checked>): boolean {
	const last = steps.at(-1);

	if (!last) {
		return true;
	}

	if (!runs.has(last.at) || last.kind === 'finish') {
		return false;
	}

	return last.kind !== 'router' || leavesRouter(last, runs, checks);
}

function leavesRouter(
	step: Step,
	runs: Map<number, number>,
	checks: Map<number, Checked>,
): boolean {
	const hasOtherwise = step.branches.some((branch) => branch.label === OTHERWISE);
	const last = checks.get(step.checks[step.checks.length - 1]);

	return (
		(!hasOtherwise && Boolean(last && last.no > 0)) ||
		step.branches.some(
			(branch, index) =>
				branchPart(step, index, checks) === 'ran' && endsHere(branch.steps, runs, checks),
		)
	);
}

function valuesOf(step: Step, walk: Walk): string[] {
	const named = new Map(
		walk.values
			.filter(({ line }) => line >= step.lines[0] && line <= step.lines[1])
			.flatMap(({ values }) => values)
			.filter(({ name }) => new RegExp(`\\b${name}\\b`).test(step.code))
			.map(({ name, value }) => [name, value]),
	);

	return [...named].map(([name, value]) => `${name} = ${value}`);
}

/**
 * Marks the way an event took through the flow.
 * @param flow The plugin's flow.
 * @param scene Its nodes and connections.
 * @param walk What ran.
 * @returns The mark of each node and connection.
 */
export function lightUp(flow: Flow, scene: Scene, walk: Walk): Lit {
	const runs = new Map(walk.ran.map((ran) => [ran.at, ran.runs]));
	const checks = new Map(walk.checked.map((check) => [check.at, check]));
	const nodes = new Map<string, Mark>();
	const exits = new Map<string, Part>();

	function visitStep(step: Step) {
		const count = runs.get(step.at) ?? 0;
		const asked = step.checks.flatMap((at) => checks.get(at) ?? []);
		const notes = [
			...(count > 1 ? [`${count}×`] : []),
			...asked.map(checkText),
			...(count > 0 && step.branches.length === 0
				? valuesOf(step, walk).slice(0, MOST_VALUES)
				: []),
		];

		nodes.set(stepKey(step.pointer), { part: count > 0 ? 'ran' : 'idle', notes });

		if (step.kind === 'router') {
			const isLeft = count > 0 && leavesRouter(step, runs, checks);

			nodes.set(`join|${step.pointer}`, { part: isLeft ? 'ran' : 'idle', notes: [] });

			for (const [index, branch] of step.branches.entries()) {
				exits.set(branch.block, count > 0 ? branchPart(step, index, checks) : 'idle');
			}
		}

		for (const branch of step.branches) {
			visitBranch(branch);
		}
	}

	function visitBranch(branch: Branch) {
		const hasStarted = branch.steps.length > 0 && runs.has(branch.steps[0].at);

		nodes.set(`start|${branch.block}`, { part: hasStarted ? 'ran' : 'idle', notes: [] });
		nodes.set(`end|${branch.block}`, {
			part: hasStarted && endsHere(branch.steps, runs, checks) ? 'ran' : 'idle',
			notes: [],
		});

		for (const step of branch.steps) {
			visitStep(step);
		}
	}

	for (const lane of flow.lanes) {
		for (const branch of lane.branches) {
			visitBranch(branch);
		}
	}

	const isLit = (key: string) => nodes.get(key)?.part === 'ran';

	function edgePart(edge: SceneEdge): Part {
		const from = scene.nodes.find((node) => node.key === edge.from);

		if (from?.kind === 'router' && from.step) {
			if (edge.insert) {
				return exits.get(edge.insert.block) ?? 'idle';
			}

			const last = checks.get(from.step.checks[from.step.checks.length - 1]);

			return !isLit(edge.from) ? 'idle' : last && last.no > 0 ? 'ran' : 'skipped';
		}

		if (edge.kind === 'attach') {
			return isLit(edge.to.replace(/^pool\|/, 'start|')) ? 'ran' : 'idle';
		}

		return isLit(edge.from) && isLit(edge.to) ? 'ran' : 'idle';
	}

	return { nodes, edges: new Map(scene.edges.map((edge) => [edge.key, edgePart(edge)])) };
}

/**
 * Lists everything known about one step at the followed moment.
 * @param step The step.
 * @param walk What ran.
 * @returns The sentences, none when it did not run.
 */
export function stepStory(step: Step, walk: Walk): string[] {
	const count = walk.ran.find((ran) => ran.at === step.at)?.runs ?? 0;

	if (count === 0) {
		return ['It did not run.'];
	}

	const told = walk.checked
		.filter((check) => step.checks.includes(check.at))
		.flatMap((check) => [
			`Line ${check.line}: ${checkText(check)}`,
			...check.compared.map(({ text, left, right }) => `${text}: ${left} and ${right}`),
		]);

	return [`It ran ${count === 1 ? 'once' : `${count} times`}.`, ...told, ...valuesOf(step, walk)];
}

/** Follows a moment from the History through the flow. */
export class FlowWay {
	readonly #followed = cell<Followed | null>(null);
	readonly #asking = cell(false);
	readonly #problem = cell('');
	private latest = 0;

	constructor(private readonly ask: (moment: number) => Promise<Answer>) {}

	/** @returns The followed moment, or nothing. */
	get followed(): Followed | null {
		return this.#followed.get();
	}

	/** @returns True while the second phone repeats the moment. */
	get asking(): boolean {
		return this.#asking.get();
	}

	/** @returns Why the moment could not be followed, or an empty text. */
	get problem(): string {
		return this.#problem.get();
	}

	/**
	 * Repeats a moment and keeps the way it took.
	 * @param moment The moment.
	 * @param source The code it goes through.
	 */
	async follow(moment: number, source: string) {
		this.latest += 1;
		const mine = this.latest;

		this.#problem.set('');
		this.#asking.set(true);

		try {
			const answer = await this.ask(moment);

			if (mine === this.latest) {
				this.#followed.set({ moment, source, ...answer });
			}
		} catch (error) {
			if (mine === this.latest) {
				this.#followed.set(null);
				this.#problem.set((error as Error).message);
			}
		} finally {
			if (mine === this.latest) {
				this.#asking.set(false);
			}
		}
	}

	/** Shows the flow without a moment again. */
	clear() {
		this.latest += 1;
		this.#asking.set(false);
		this.#problem.set('');
		this.#followed.set(null);
	}
}
