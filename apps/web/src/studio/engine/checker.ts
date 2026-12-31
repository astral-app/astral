import type { CheckAnswer, CheckReply, CheckRequest, IconFiles } from './check-worker';
import type { Checked, KnownApi, Marks } from './checking';
import { compiledEngine } from './compiled-engine';
import type { PluginFiles } from '~/studio/workspace/plugin-files';
import type { Found as FoundFunction } from './rust/function-finder-search.gen';
import type { RestyleRequest } from './rust/studio-icon-recipe.gen';

type Waiting = { resolve: (value: CheckAnswer) => void; reject: (error: Error) => void };

type Body<Each = CheckRequest> = Each extends CheckRequest ? Omit<Each, 'id'> : never;

const waiting = new Map<number, Waiting>();
let nextId = 0;
let starting: Promise<Worker> | undefined;

function receive({ data }: MessageEvent<CheckReply>) {
	const asked = waiting.get(data.id);

	waiting.delete(data.id);

	if ('error' in data) {
		asked?.reject(new Error(data.error));
	} else {
		asked?.resolve(data.value);
	}
}

function ask(worker: Worker, body: Body): Promise<CheckAnswer> {
	nextId += 1;

	const id = nextId;

	return new Promise((resolve, reject) => {
		waiting.set(id, { resolve, reject });
		worker.postMessage({ ...body, id });
	});
}

async function start(): Promise<Worker> {
	const { module } = await compiledEngine();
	const worker = new Worker(new URL('./check-worker.ts', import.meta.url), { type: 'module' });

	worker.addEventListener('message', receive);
	await ask(worker, { kind: 'start', module });

	return worker;
}

async function send<T extends NonNullable<CheckAnswer>>(body: Body): Promise<T> {
	starting ??= start();
	starting.catch(() => {
		starting = undefined;
	});

	return (await ask(await starting, body)) as T;
}

/**
 * Compiles and lints a file away from the page, so typing never waits for it.
 * @param source The file's text.
 * @param known The API it may use.
 * @param failure Why the last run failed, for a file that compiles.
 * @param files The plugin's other files.
 * @returns Its problems, warnings and cost.
 */
export function checkFile(
	source: string,
	known: KnownApi,
	failure: string | null,
	files: PluginFiles,
): Promise<Checked> {
	return send({ kind: 'check', source, known, failure, files });
}

/**
 * Reads a file's inline hints and foldable ranges away from the page.
 * @param text The file's text.
 * @param files The plugin's other files.
 * @returns What the language server answered.
 */
export function marksOf(text: string, files: PluginFiles): Promise<Marks> {
	return send({ kind: 'marks', text, files });
}

/**
 * Finds the built-in functions that turn the inputs into the wanted answers, away from the page.
 * @param question One example per line, such as `"a,b", "," -> { "a", "b" }`.
 * @returns The calls that fit, the simplest first. Rejects when an example can't be read.
 */
export function functionsFor(question: string): Promise<FoundFunction[]> {
	return send({ kind: 'functions', question });
}

/**
 * Redraws icons by a pack's recipe, away from the page.
 * @param request The recipe and the icons.
 * @returns The icons it changes. Icons in colour are left out.
 */
export function restyledIcons(request: RestyleRequest): Promise<IconFiles> {
	return send({ kind: 'restyle', request });
}
