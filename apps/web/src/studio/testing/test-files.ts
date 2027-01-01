import type { TestFile } from '~/studio/engine/rust/studio-phone.gen';

const PHONE_TESTS = 'tests/phone/';
const STATES_A_RULE = /\bphone\.(?:always|soon)\b/;

/**
 * The test files of a project that run with mocks: every `tests/*.lua` path outside `tests/phone`.
 * @param files The project's files by path.
 * @returns The test paths, sorted.
 */
export function testFiles(files: Record<string, string>): string[] {
	return Object.keys(files)
		.filter(
			(path) =>
				path.startsWith('tests/') && path.endsWith('.lua') && !path.startsWith(PHONE_TESTS),
		)
		.toSorted();
}

/**
 * The test files of a project that run on a simulated phone: every `tests/phone/*.lua` path.
 * @param files The project's files by path.
 * @returns The test paths, sorted.
 */
export function phoneTestFiles(files: Record<string, string>): string[] {
	return Object.keys(files)
		.filter((path) => path.startsWith(PHONE_TESTS) && path.endsWith('.lua'))
		.toSorted();
}

/**
 * The phone tests that say what must hold with `phone.always` or `phone.soon`, for the bug finder to break.
 * @param files The project's files by path.
 * @returns The tests.
 */
export function ruleFiles(files: Record<string, string>): TestFile[] {
	return phoneTestFiles(files)
		.map((file) => ({ file, source: files[file] ?? '' }))
		.filter(({ source }) => STATES_A_RULE.test(source));
}
