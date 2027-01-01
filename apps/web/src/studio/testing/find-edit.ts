import type { Session } from '~/studio/session';
import type { EditState, EditStep } from '~/studio/edit-history';
import { MAIN_FILE } from '~/studio/workspace/plugin-files';

import { firstFailing, sameError } from './first-failing';
import { runTests, type Platform } from './run-tests';

export type FoundEdit =
	| { kind: 'edits'; steps: EditStep[]; before: EditState; after: EditState; back: number }
	| { kind: 'always' }
	| { kind: 'stopped' };

/** A failing test, its text, and its error. The platform is missing for a test on the phone. */
export type Failure = { file: string; source: string; platform?: Platform; error: string };

async function problemIn(
	session: Session,
	state: EditState,
	failure: Failure,
): Promise<string | undefined> {
	if (!failure.platform) {
		return session.control.testUnseen(session.addon(state), failure.file, failure.source);
	}

	const results = await runTests({
		...state.files,
		[failure.file]: failure.source,
		[MAIN_FILE]: state.source,
	});
	const own = results.find(
		({ file, platform }) => file === failure.file && platform === failure.platform,
	);

	return own?.ok ? undefined : (own?.error ?? 'The test did not run.');
}

/**
 * Tries earlier versions of the open addon, away from the page, to find the edit that made a test fail. Every version
 * is tried with the test as it is now.
 * @param session The session with the addon and its edits.
 * @param failure The failing test and its error.
 * @param isStopped Whether to end early.
 * @returns The edit, or the edits it is among when versions between them fail in other ways.
 */
export async function findEdit(
	session: Session,
	failure: Failure,
	isStopped: () => boolean,
): Promise<FoundEdit> {
	const steps = session.edits.past;
	const states = [...steps.map(({ state }) => state), session.editState()];
	const wanted = sameError(failure.error);
	const found = await firstFailing(
		states.length,
		async (index) => {
			const problem = await problemIn(session, states[index]!, failure);

			if (problem === undefined) {
				return 'passes';
			}

			return sameError(problem) === wanted ? 'fails' : 'unclear';
		},
		isStopped,
	);

	if (found === undefined) {
		return { kind: 'stopped' };
	}

	if (found === 'always') {
		return { kind: 'always' };
	}

	return {
		kind: 'edits',
		steps: steps.slice(found.good, found.bad),
		before: states[found.good]!,
		after: states[found.bad]!,
		back: steps.length - found.good,
	};
}
