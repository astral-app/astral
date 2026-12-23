import { compiledEngine } from '~/studio/engine/compiled-engine';
import { fetchText, longString } from '~/studio/session';

import { runOnLanes, workerCount } from './test-pool';
import type { TestJob, TestReply } from './test-worker';

import harness from '../../../../../crates/studio/lua/test-harness.lua?raw';
import property from '../../../../../crates/tools/support/property.lua?raw';
import standalone from '../../../../../crates/tools/support/standalone-harness.lua?raw';
import utilities from '../../../../../crates/tools/support/test-utilities.lua?raw';
import prelude from '../../../../../crates/lua/src/prelude.lua?raw';

export type Platform = 'ios' | 'android';

export type TestResult = {
	file: string;
	platform: Platform;
	ok: boolean;
	output: string[];
	error?: string;
	milliseconds: number;
};

type HarnessReply = { ok: boolean; output: string[]; error?: string };

const PLATFORMS: Platform[] = ['ios', 'android'];

let sdk: Promise<string> | undefined;

function filesTable(files: Record<string, string>): string {
	const entries = Object.entries(files).map(
		([path, text]) => `[ ${longString(path)} ] = ${longString(text)}`,
	);

	return `{\n${entries.join(',\n')}\n}`;
}

function program(
	files: Record<string, string>,
	file: string,
	platform: Platform,
	source: string,
): string {
	return [
		`TEST_FILES = ${filesTable(files)}`,
		`TEST_PATH, TEST_PLATFORM = ${longString(file)}, ${longString(platform)}`,
		`TEST_CLOCK = ${Math.floor(Date.now() / 1000)}`,
		`TEST_SDK, TEST_PRELUDE, TEST_PROPERTY = ${longString(source)}, ${longString(prelude)}, ${longString(property)}`,
		`TEST_STANDALONE, TEST_UTILITIES = ${longString(standalone)}, ${longString(utilities)}`,
		harness,
	].join('\n');
}

function parseReply(text: string): HarnessReply {
	try {
		return JSON.parse(text) as HarnessReply;
	} catch {
		return { ok: false, output: [], error: text || 'The test harness returned nothing.' };
	}
}

/**
 * The test files of a project: every `tests/*.lua` path.
 * @param files The project's files by path.
 * @returns The test paths, sorted.
 */
export function testFiles(files: Record<string, string>): string[] {
	return Object.keys(files)
		.filter((path) => path.startsWith('tests/') && path.endsWith('.lua'))
		.toSorted();
}

type Job = { file: string; platform: Platform; program: string };

function testWorker(): Worker {
	return new Worker(new URL('./test-worker.ts', import.meta.url), { type: 'module' });
}

function runOn(
	worker: Worker,
	module: WebAssembly.Module,
	id: number,
	job: Job,
): Promise<TestReply> {
	return new Promise((resolve) => {
		const answered = (event: MessageEvent<TestReply>) => {
			if (event.data.id !== id) {
				return;
			}

			worker.removeEventListener('message', answered);
			resolve(event.data);
		};

		worker.addEventListener('message', answered);
		worker.postMessage({
			id,
			module,
			program: job.program,
			file: job.file,
		} satisfies TestJob);
	});
}

/**
 * Every test file paired with each platform, in the order the grid shows them.
 * @param files The project's files by path.
 * @returns The file and platform of each cell.
 */
export function testCells(files: Record<string, string>): { file: string; platform: Platform }[] {
	return testFiles(files).flatMap((file) => PLATFORMS.map((platform) => ({ file, platform })));
}

/**
 * Runs each test file against the project on both platforms, in parallel Web Workers with their own Pluto.
 * @param files The project's files by path, `main.lua` and `tests/*.lua` among them.
 * @param finished Called as each file and platform ends, with its place in `testCells(files)`.
 * @returns One result per test file and platform, in `testCells` order.
 */
export async function runTests(
	files: Record<string, string>,
	finished: (index: number, result: TestResult) => void = () => undefined,
): Promise<TestResult[]> {
	sdk ??= fetchText('astral.lua');
	const [source, { module }] = await Promise.all([sdk, compiledEngine()]);
	const jobs: Job[] = testCells(files).map(({ file, platform }) => ({
		file,
		platform,
		program: program(files, file, platform, source),
	}));
	const workers = Array.from(
		{ length: workerCount(jobs.length, navigator.hardwareConcurrency) },
		testWorker,
	);
	let sent = 0;

	try {
		return await runOnLanes(
			jobs,
			workers.length,
			async (job, lane) => {
				sent += 1;
				const reply = await runOn(workers[lane] as Worker, module, sent, job);

				return {
					file: job.file,
					platform: job.platform,
					...parseReply(reply.text),
					milliseconds: reply.milliseconds,
				};
			},
			finished,
		);
	} finally {
		for (const worker of workers) {
			worker.terminate();
		}
	}
}
