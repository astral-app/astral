import type { JsonObject } from '~/json';
import type { Session } from '~/studio/session';
import { runTests, testFiles, type TestResult } from '~/studio/testing/run-tests';
import { playScenario, type ScenarioStep, type StepOutcome } from '~/studio/testing/scenario';
import { MAIN_FILE, pathProblem, pathsOf, type PluginFiles } from '~/studio/workspace/plugin-files';

import { runReport, searchApi } from './pair-tools';
import { inFront, screenLines } from './screen-lines';

const SETTLE_MS = 600;
const SETTLE_LINK_MS = 3000;
const LONGEST_SETTLE_MS = 12_000;
const POLL_MS = 200;

type ToolHints = { readOnlyHint?: boolean; untrustedContentHint?: boolean };

/** A tool as `document.modelContext.registerTool` takes it. */
export type AgentTool = {
	name: string;
	description: string;
	inputSchema: JsonObject;
	annotations: ToolHints;
	execute: (input: Record<string, unknown>) => Promise<string>;
};

/** The part of WebMCP the studio uses. */
export type ModelContext = {
	registerTool: (tool: AgentTool, options: { signal: AbortSignal }) => Promise<void> | void;
};

/** What the tools reach: the open plugin and its simulated phone, and nothing that publishes or sends. */
export type AgentSession = Pick<
	Session,
	| 'checked'
	| 'coEditing'
	| 'entries'
	| 'files'
	| 'hotReloading'
	| 'paths'
	| 'problems'
	| 'runSource'
	| 'source'
> & { control: Pick<Session['control'], 'addonId' | 'notes' | 'phone' | 'problem'> };

type RunTests = (files: PluginFiles) => Promise<TestResult[]>;

function wait(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function schema(properties: Record<string, string>, required = Object.keys(properties)) {
	return {
		type: 'object',
		properties: Object.fromEntries(
			Object.entries(properties).map(([name, description]) => [
				name,
				{ type: 'string', description },
			]),
		),
		required,
		additionalProperties: false,
	};
}

function text(input: Record<string, unknown>, name: string): string {
	const value = input[name];

	if (typeof value !== 'string') {
		throw new TypeError(`${name} must be text.`);
	}

	return value;
}

function refuseSharedEdit(session: AgentSession) {
	if (session.hotReloading) {
		throw new Error(
			'Edits go to a real phone while hot reload is on. The author must stop it.',
		);
	}

	if (session.coEditing) {
		throw new Error(
			'Edits go to another person while editing together. The author must stop it.',
		);
	}
}

function testReport(results: TestResult[]): string {
	return results
		.map(({ file, platform, ok, output, error }) =>
			[`${ok ? 'passed' : 'failed'}: ${file} on ${platform}`, ...output, error ?? '']
				.filter(Boolean)
				.join('\n'),
		)
		.join('\n');
}

/** Answers a failure in words, as the browser keeps an error's message from the agent. */
function told(execute: AgentTool['execute']): AgentTool['execute'] {
	return (input) => execute(input).catch((error: Error) => `error: ${error.message}`);
}

/**
 * The studio's tools for an AI agent built into the browser.
 * @param session The studio session they work in.
 * @param test Runs the plugin's tests.
 * @returns The tools.
 */
export function agentTools(session: AgentSession, test: RunTests = runTests): AgentTool[] {
	function screen(): string {
		const lines = screenLines(inFront(session.control.phone.frame?.tree ?? null));

		return lines.length > 0 ? lines.join('\n') : 'The screen shows no text or controls.';
	}

	async function calmScreen(quiet: number): Promise<string> {
		const deadline = Date.now() + LONGEST_SETTLE_MS;
		let shown = screen();
		let since = Date.now();

		while (Date.now() - since < quiet && Date.now() < deadline) {
			await wait(POLL_MS);
			const next = screen();

			if (next !== shown) {
				shown = next;
				since = Date.now();
			}
		}

		return shown;
	}

	async function play(step: ScenarioStep, quiet = SETTLE_MS): Promise<string> {
		const outcomes: StepOutcome[] = [];

		await playScenario(session.control.phone, [step], session.control.addonId, (outcome) =>
			outcomes.push(outcome),
		);

		const failed = outcomes.find((outcome) => !outcome.passed);

		if (failed) {
			throw new Error(failed.detail);
		}

		return calmScreen(quiet);
	}

	const tools: AgentTool[] = [
		{
			name: 'search_api',
			description:
				'Searches the astral plugin API. Look up every astral.* call here before using it.',
			inputSchema: schema({ query: 'Words to search for, such as "toast"' }),
			annotations: { readOnlyHint: true },
			execute: async (input) => searchApi(session.entries.values(), text(input, 'query')),
		},
		{
			name: 'read_plugin',
			description:
				'Reads a file of the plugin open in the studio, written in Pluto, a Lua dialect. Lists the other files first.',
			inputSchema: schema({ path: `The file's path, ${MAIN_FILE} by default` }, []),
			annotations: { readOnlyHint: true, untrustedContentHint: true },
			execute: async (input) => {
				const path = input.path === undefined ? MAIN_FILE : text(input, 'path');
				const files: PluginFiles = { ...session.files, [MAIN_FILE]: session.source };
				const source = Object.hasOwn(files, path) ? files[path] : undefined;

				if (source === undefined) {
					throw new Error(`The plugin has no ${path}.`);
				}

				return `Files: ${pathsOf(session.paths).join(', ')}\n${path}:\n${source}`;
			},
		},
		{
			name: 'write_plugin',
			description:
				'Replaces or adds a whole file of the open plugin and restarts the plugin on the simulated phone. Returns lint problems, whether it started, and its log.',
			inputSchema: schema(
				{
					source: "The file's complete text",
					path: `The file's path, ${MAIN_FILE} by default; tests go in tests/<name>.lua`,
				},
				['source'],
			),
			annotations: { untrustedContentHint: true },
			execute: async (input) => {
				const source = text(input, 'source');
				const path = input.path === undefined ? MAIN_FILE : text(input, 'path');
				const problem = path === MAIN_FILE ? undefined : pathProblem(path);

				if (problem) {
					throw new Error(problem);
				}

				refuseSharedEdit(session);

				if (path !== MAIN_FILE) {
					session.files = { ...session.files, [path]: source };
				}

				await session.runSource(path === MAIN_FILE ? source : session.source);
				await wait(SETTLE_MS);
				await session.checked;

				return runReport(
					session.problems,
					session.control.problem,
					session.control.notes.map((line) => line.text),
				);
			},
		},
		{
			name: 'read_screen',
			description: "Lists the texts and controls on the simulated phone's screen.",
			inputSchema: schema({}),
			annotations: { readOnlyHint: true, untrustedContentHint: true },
			execute: async () => screen(),
		},
		{
			name: 'tap',
			description:
				'Presses a control on the simulated phone and lists what the screen shows afterwards.',
			inputSchema: schema({
				target: 'The control\'s id as read_screen lists it, or "text:" and the text it shows',
			}),
			annotations: { untrustedContentHint: true },
			execute: async (input) => play({ press: text(input, 'target') }),
		},
		{
			name: 'open_page',
			description:
				'Opens a page of astral on the simulated phone, which takes some seconds, and lists what the screen shows. Use read_screen again when it is not there yet.',
			inputSchema: schema({
				target: 'An astral:// link, or "settings <page>", such as "settings plugins"',
			}),
			annotations: { untrustedContentHint: true },
			execute: async (input) => play({ open: text(input, 'target') }, SETTLE_LINK_MS),
		},
		{
			name: 'run_tests',
			description: "Runs the plugin's tests/*.lua files for iOS and Android.",
			inputSchema: schema({}),
			annotations: { readOnlyHint: true, untrustedContentHint: true },
			execute: async () => {
				const files = { ...session.files, [MAIN_FILE]: session.source };

				return testFiles(files).length > 0
					? testReport(await test(files))
					: 'The plugin has no tests. Add tests/<name>.lua with write_plugin.';
			},
		},
	];

	return tools.map((tool) => ({ ...tool, execute: told(tool.execute) }));
}

/**
 * Offers the studio's tools to the browser's agent, where the browser has WebMCP.
 * @param session The studio session they work in.
 * @param context The browser's WebMCP entry point.
 * @returns Takes the tools away again.
 */
export function offerToAgent(
	session: AgentSession,
	context = (document as Document & { modelContext?: ModelContext }).modelContext,
): () => void {
	const offered = new AbortController();

	for (const tool of context ? agentTools(session) : []) {
		void Promise.resolve(context?.registerTool(tool, { signal: offered.signal })).catch(
			(error: Error) => {
				if (!offered.signal.aborted) {
					console.error(`Failed to offer ${tool.name} to the browser's agent:`, error);
				}
			},
		);
	}

	return () => offered.abort();
}
