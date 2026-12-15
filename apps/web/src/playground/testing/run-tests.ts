import { fetchText, longString } from '~/playground/session';
import { engine } from '~/playground/engine/engine';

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

/**
 * Runs each test file against the project on both platforms, in the playground's Pluto.
 * @param files The project's files by path, `main.lua` and `tests/*.lua` among them.
 * @returns One result per test file and platform.
 */
export async function runTests(files: Record<string, string>): Promise<TestResult[]> {
	sdk ??= fetchText('astral.lua');
	const source = await sdk;
	const results: TestResult[] = [];

	for (const file of testFiles(files)) {
		for (const platform of PLATFORMS) {
			const started = performance.now();
			const reply = parseReply(engine.test(program(files, file, platform, source), file));

			results.push({ file, platform, ...reply, milliseconds: performance.now() - started });
		}
	}

	return results;
}
