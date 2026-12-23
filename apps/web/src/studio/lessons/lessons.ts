import type { PhoneControl } from '~/studio/phone-control';
import { playScenario } from '~/studio/testing/scenario';

import { checkProblem, missingCall, type Lesson, type LessonStep } from './lesson-steps';

export type LessonResult = { passed: boolean; detail?: string };

const ORDER = ['greeting', 'counter', 'author-pill', 'slash-command', 'events'];

const files = import.meta.glob<Lesson>('../../../../../packages/lessons/*.toml', {
	import: 'default',
	eager: true,
});

const START = 'lesson:';

/** Every lesson, easiest first. */
export const lessons: Lesson[] = Object.values(files).toSorted(
	(left, right) => ORDER.indexOf(left.id) - ORDER.indexOf(right.id),
);

/**
 * @param id A lesson's id.
 * @returns The lesson, or undefined when there is none by that name.
 */
export function lessonNamed(id: string | undefined): Lesson | undefined {
	return lessons.find((lesson) => lesson.id === id);
}

/**
 * What the New addon dialog calls starting from a lesson.
 * @param id The lesson's id.
 * @returns The start's id.
 */
export function lessonStart(id: string): string {
	return `${START}${id}`;
}

/**
 * @param start What a new addon starts from.
 * @returns The lesson's id, or undefined when it starts from something else.
 */
export function lessonIn(start: string): string | undefined {
	return start.startsWith(START) ? start.slice(START.length) : undefined;
}

/**
 * Checks a step against the plugin as it runs on the phone now.
 * @param control The phone.
 * @param step The step.
 * @returns Whether it passed, and what is missing when it did not.
 */
export async function checkStep(control: PhoneControl, step: LessonStep): Promise<LessonResult> {
	if (control.problem) {
		return { passed: false, detail: control.problem };
	}

	const checks = step.checks ?? [];
	let done = 0;
	let failed: string | undefined;

	await playScenario(control.phone, checks, control.addonId, (outcome) => {
		if (!outcome.passed) {
			failed = checkProblem(checks[done]) ?? outcome.detail ?? 'That does not work yet.';
		}

		done += 1;
	});

	if (failed) {
		return { passed: false, detail: failed };
	}

	const made = new Set(
		control.activity.entries.flatMap((entry) =>
			entry.kind === 'call' && entry.plugin === control.addonId ? [entry.path] : [],
		),
	);
	const missing = missingCall(step, made);

	return missing
		? { passed: false, detail: `The plugin has not called ${missing} yet.` }
		: { passed: true };
}
