import { expect, test } from 'bun:test';

import { isReady, listed, runReady, type Finding, type ReadyStep } from '~/studio/ready/ready';

function step(id: string, run: () => Promise<Finding[]>): ReadyStep {
	return { id, name: id, run };
}

const quiet = step('quiet', async () => []);
const noted = step('noted', async () => [{ about: 'tests', title: 'No tests', soft: true }]);
const wrong = step('wrong', async () => [{ about: 'name', title: 'Bad name' }]);
const broken = step('broken', async () => {
	throw new Error('The phone did not start');
});

function run(...steps: ReadyStep[]) {
	return runReady(
		steps,
		() => undefined,
		() => false,
	);
}

test('an addon is ready only when every check ended without a problem', async () => {
	expect(isReady(await run(quiet, noted))).toBe(true);
	expect(isReady(await run(quiet, wrong))).toBe(false);
	expect(isReady(await run(quiet, broken))).toBe(false);
	expect(isReady([])).toBe(false);
});

test('any check that finds something keeps it from being ready, wherever it stands', async () => {
	for (const place of [0, 1, 2]) {
		const steps = [quiet, noted, quiet];

		steps.splice(place, 0, wrong);
		expect(isReady(await run(...steps))).toBe(false);
	}
});

test('stopping early is not ready', async () => {
	let done = 0;
	const results = await runReady(
		[quiet, quiet, quiet],
		(now) => (done = now.filter(({ state }) => state === 'done').length),
		() => done === 2,
	);

	expect(isReady(results)).toBe(false);
});

test('problems come before notes and each thing is listed once', async () => {
	const results = await run(noted, wrong, { ...wrong, id: 'again' }, broken);

	expect(listed(results).map(({ finding }) => finding.title)).toEqual([
		'Bad name',
		'broken could not be checked',
		'No tests',
	]);
});
