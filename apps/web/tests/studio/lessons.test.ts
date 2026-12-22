import { expect, test } from 'bun:test';

import {
	checkProblem,
	isPassive,
	missingCall,
	type LessonStep,
} from '~/studio/lessons/lesson-steps';
import { Projects } from '~/studio/workspace/projects';

function step(part: Partial<LessonStep>): LessonStep {
	return { title: '', text: '', hint: '', solution: '', ...part };
}

test('only steps that just look at the phone are checked on their own', () => {
	expect(isPassive(step({ checks: [{ wait: 'text:Hi', seconds: 3 }] }))).toBe(true);
	expect(isPassive(step({ calls: ['astral.events.on'] }))).toBe(true);
	expect(isPassive(step({ checks: [{ wait: 'text:Add' }, { press: 'text:Add' }] }))).toBe(false);
	expect(isPassive(step({ checks: [{ eval: 'return 1' }] }))).toBe(false);
});

test('a step names the first call it still waits for', () => {
	const calls = ['astral.time.after', 'astral.toasts.info'];

	expect(missingCall(step({ calls }), new Set(['time.after']))).toBe('astral.toasts.info');
	expect(missingCall(step({ calls }), new Set(['time.after', 'toasts.info']))).toBeUndefined();
});

test('a failed check reads as a sentence', () => {
	expect(checkProblem({ wait: 'text:Counter' })).toBe('The phone does not show “Counter” yet.');
	expect(checkProblem({ gone: 'text:Hi' })).toBe('The phone still shows “Hi”.');
	expect(checkProblem({ press: 'text:Add' })).toBe(
		'There is no “Add” to press on the phone yet.',
	);
	expect(checkProblem({ eval: 'return 1' })).toBeUndefined();
});

test('an addon keeps its place in a lesson when it is saved', () => {
	const projects = new Projects();
	const project = projects.home().id;
	const added = projects.addAddon(project, {
		kind: 'plugin',
		name: 'Counter',
		source: '',
		lesson: { id: 'counter', step: 0 },
	});
	const open = { project, addon: added?.id ?? '' };

	projects.reachStep(open, 2);
	projects.save(open, { name: 'Counter', source: 'print(1)' });

	expect(projects.find(open)?.lesson).toEqual({ id: 'counter', step: 2 });
});
