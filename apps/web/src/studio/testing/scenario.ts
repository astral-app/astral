import type { JsonValue } from '~/json';
import harness from '../../../../../crates/studio/lua/scenario-harness.lua?raw';
import { engine } from '~/studio/engine/engine';
import type { SimulatedPhone } from '~/studio/engine/phone';
import { stringifyToml } from '~/studio/engine/tools';
import { phoneSnapshot } from '~/studio/sim/phone-canvas';

export type ScenarioStep = {
	open?: string;
	press?: string;
	after?: number;
	wait?: string;
	gone?: string;
	seconds?: number;
	eval?: string;
	plugin?: string;
	expect?: string;
	pause?: number;
	screenshot?: string;
};

export type StepOutcome = { step: string; passed: boolean; detail?: string; picture?: string };

export type ScreenNode = { props?: Record<string, JsonValue>; children?: ScreenNode[] };

const DEFAULT_WAIT_SECONDS = 10;
const POLL_MS = 200;
const MAX_PAUSE_SECONDS = 60;
const SNAPSHOT_WIDTH = 240;

/**
 * Runs a scenario script and lists the steps it asks for, without touching the phone.
 * @param source The Lua script.
 * @returns The steps, or the script's error.
 */
export function recordScenario(source: string): { steps: ScenarioStep[] } | { error: string } {
	return JSON.parse(engine.test(harness, source)) as
		| { steps: ScenarioStep[] }
		| { error: string };
}

/**
 * Writes steps as a scenario file for `whizzler astral e2e`.
 * @param name The scenario's name.
 * @param steps The steps.
 * @param plugin The addon an eval step runs in when it names none.
 * @returns The TOML text.
 */
export function scenarioToml(name: string, steps: ScenarioStep[], plugin: string): string {
	return stringifyToml({
		name,
		steps: steps.map((step) => (step.eval !== undefined ? { plugin, ...step } : step)),
	});
}

function describe(step: ScenarioStep): string {
	const [kind, value] = Object.entries(step)[0] ?? ['step', ''];

	return `${kind} ${String(value)}`;
}

function wait(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function textOf(props: Record<string, JsonValue>): string {
	const spans = Array.isArray(props.spans) ? props.spans : [];
	const spanText = spans
		.map((span) =>
			span &&
			typeof span === 'object' &&
			!Array.isArray(span) &&
			typeof span.text === 'string'
				? span.text
				: '',
		)
		.join('');

	return `${typeof props.text === 'string' ? props.text : ''}${spanText}`;
}

/**
 * Whether a node of the phone's screen is what a locator names, as `whizzler astral e2e` matches.
 * @param node The node.
 * @param locator `id:<accessibility id>` (a trailing `*` matches a prefix), or `text:<shown text>`.
 * @returns Whether it matches.
 */
export function nodeMatches(node: ScreenNode, locator: string): boolean {
	const props = node.props ?? {};

	if (locator.startsWith('id:')) {
		const wanted = locator.slice(3);
		const own = typeof props.accessibilityId === 'string' ? props.accessibilityId : '';

		return wanted.endsWith('*') ? own.startsWith(wanted.slice(0, -1)) : own === wanted;
	}

	const text = locator.startsWith('text:') ? locator.slice(5) : locator;
	const label = typeof props.accessibilityLabel === 'string' ? props.accessibilityLabel : '';

	return textOf(props).includes(text) || label.includes(text);
}

/**
 * Whether anything on a screen tree matches a locator.
 * @param tree The tree.
 * @param locator The locator.
 * @returns Whether it is shown.
 */
export function shownIn(tree: ScreenNode, locator: string): boolean {
	return (
		nodeMatches(tree, locator) || (tree.children ?? []).some((child) => shownIn(child, locator))
	);
}

type Shows = (node: ScreenNode) => boolean;

function namedAround(tree: ScreenNode, shows: Shows, around: string): string | undefined {
	const own = tree.props?.accessibilityId;
	const name = typeof own === 'string' && own ? own : around;

	for (const child of tree.children ?? []) {
		const found = namedAround(child, shows, name);

		if (found) {
			return found;
		}
	}

	return name && shows(tree) ? name : undefined;
}

function showsExactly(node: ScreenNode, text: string): boolean {
	const props = node.props ?? {};

	return textOf(props) === text || props.accessibilityLabel === text;
}

/**
 * The control to press for what a scenario names.
 * @param tree The phone's screen.
 * @param target An accessibility id, or `text:<shown text>` for the control around that text.
 * @returns The control's accessibility id, or undefined when no control shows the text.
 */
export function pressTarget(tree: ScreenNode, target: string): string | undefined {
	if (!target.startsWith('text:')) {
		return target;
	}

	const text = target.slice('text:'.length);

	return (
		namedAround(tree, (node) => showsExactly(node, text), '') ??
		namedAround(tree, (node) => nodeMatches(node, target), '')
	);
}

async function controlNamed(phone: SimulatedPhone, target: string): Promise<string | undefined> {
	if (!target.startsWith('text:')) {
		return target;
	}

	const { body } = await phone.dev('POST', '/screen');

	return pressTarget((body ?? {}) as ScreenNode, target);
}

async function onScreen(phone: SimulatedPhone, locator: string): Promise<boolean> {
	const { body } = await phone.dev('POST', '/screen');

	return Boolean(body) && typeof body === 'object' && shownIn(body as ScreenNode, locator);
}

async function waitFor(phone: SimulatedPhone, locator: string, present: boolean, seconds: number) {
	const deadline = Date.now() + seconds * 1000;

	while (Date.now() < deadline) {
		if ((await onScreen(phone, locator)) === present) {
			return;
		}

		await wait(POLL_MS);
	}

	throw new Error(`${locator} did not ${present ? 'appear' : 'go away'} within ${seconds} s`);
}

function linkFor(target: string): string {
	if (target.startsWith('settings ')) {
		return `astral://settings/${target.slice('settings '.length)}`;
	}

	if (target.startsWith('astral://')) {
		return target;
	}

	throw new Error(`the studio opens settings pages and astral:// links, not ${target}`);
}

async function evaluate(phone: SimulatedPhone, step: ScenarioStep, plugin: string) {
	const deadline = Date.now() + (step.seconds ?? DEFAULT_WAIT_SECONDS) * 1000;
	let last = '';

	do {
		const { body } = await phone.dev('POST', '/eval', {
			plugin: step.plugin ?? plugin,
			code: step.eval ?? '',
		});
		const reply = body as { result?: string; error?: string };

		if (reply.error) {
			throw new Error(reply.error);
		}

		last = reply.result ?? '';

		if (step.expect === undefined || last.trim() === step.expect.trim()) {
			return last;
		}

		await wait(POLL_MS);
	} while (Date.now() < deadline);

	throw new Error(`expected ${step.expect}, got ${last}`);
}

async function runStep(
	phone: SimulatedPhone,
	step: ScenarioStep,
	plugin: string,
): Promise<Omit<StepOutcome, 'step' | 'passed'>> {
	const seconds = step.seconds ?? DEFAULT_WAIT_SECONDS;

	if (step.open !== undefined) {
		const { body } = await phone.dev('POST', '/open', { link: linkFor(step.open) });
		const error = (body as { error?: string }).error;

		if (error) {
			throw new Error(error);
		}

		return {};
	}

	if (step.press !== undefined) {
		const identifier = await controlNamed(phone, step.press);

		if (!identifier) {
			throw new Error(`${step.press} is not on the screen`);
		}

		const { body } = await phone.dev('POST', '/press', {
			identifier,
			after: step.after ?? 0,
		});
		const reply = body as { pressed?: boolean; error?: string };

		if (!reply.pressed) {
			throw new Error(reply.error ?? `${step.press} is not on the screen`);
		}

		return {};
	}

	if (step.wait !== undefined) {
		await waitFor(phone, step.wait, true, seconds);
		return {};
	}

	if (step.gone !== undefined) {
		await waitFor(phone, step.gone, false, seconds);
		return {};
	}

	if (step.eval !== undefined) {
		return { detail: await evaluate(phone, step, plugin) };
	}

	if (step.pause !== undefined) {
		await wait(Math.min(Math.max(step.pause, 0), MAX_PAUSE_SECONDS) * 1000);
		return {};
	}

	if (step.screenshot !== undefined) {
		return { picture: phoneSnapshot(SNAPSHOT_WIDTH) ?? undefined };
	}

	throw new Error('a step needs one of open, press, wait, gone, eval, pause or screenshot');
}

/**
 * Plays steps on the simulated phone one after another, stopping at the first that fails.
 * @param phone The phone.
 * @param steps The steps.
 * @param plugin The addon an eval step runs in when it names none.
 * @param done Hears each step's outcome as it finishes.
 */
export async function playScenario(
	phone: SimulatedPhone,
	steps: ScenarioStep[],
	plugin: string,
	done: (outcome: StepOutcome) => void,
) {
	for (const step of steps) {
		try {
			done({ step: describe(step), passed: true, ...(await runStep(phone, step, plugin)) });
		} catch (error) {
			done({
				step: describe(step),
				passed: false,
				detail: error instanceof Error ? error.message : String(error),
			});
			return;
		}
	}
}
