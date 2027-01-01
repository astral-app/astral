import { For, Show, createSignal, onCleanup } from 'solid-js';

import type { EditState } from '~/studio/edit-history';
import { diffLines } from '~/studio/engine/tools';
import type { Session } from '~/studio/session';
import { MAIN_FILE } from '~/studio/workspace/plugin-files';
import { Button } from '~/ui';

import { type Failure, findEdit, type FoundEdit } from './find-edit';

type FindEditProps = Failure & { session: Session };

const TIME = new Intl.DateTimeFormat(undefined, { timeStyle: 'medium' });
const SIGNS: Record<string, string> = { added: '+ ', removed: '- ' };

function changesOf(before: EditState, after: EditState) {
	const old: Record<string, string> = { ...before.files, [MAIN_FILE]: before.source };
	const fresh: Record<string, string> = { ...after.files, [MAIN_FILE]: after.source };

	return [...new Set([...Object.keys(old), ...Object.keys(fresh)])]
		.filter((path) => old[path] !== fresh[path])
		.map((path) => ({
			path,
			lines: diffLines(old[path] ?? '', fresh[path] ?? '').filter(
				({ change }) => change === 'added' || change === 'removed',
			),
		}));
}

/**
 * Finds the edit that made a test fail and shows what it changed.
 * @param props The session, and the failing test with its error.
 * @returns A button, then what was found.
 */
export function FindEdit(props: FindEditProps) {
	const [searching, setSearching] = createSignal(false);
	const [found, setFound] = createSignal<FoundEdit>();
	const [problem, setProblem] = createSignal<string>();
	const edits = () => {
		const now = found();

		return now?.kind === 'edits' ? now : undefined;
	};
	let turn = 0;

	onCleanup(() => {
		turn += 1;
	});

	async function search() {
		const mine = (turn += 1);

		setSearching(true);
		setFound(undefined);
		setProblem(undefined);

		try {
			const result = await findEdit(
				props.session,
				{
					file: props.file,
					source: props.source,
					platform: props.platform,
					error: props.error,
				},
				() => mine !== turn,
			);

			if (mine === turn) {
				setFound(result);
			}
		} catch (failure) {
			if (mine === turn) {
				setProblem((failure as Error).message);
			}
		}

		if (mine === turn) {
			setSearching(false);
		}
	}

	return (
		<div class='find-edit'>
			<Show when={props.session.edits.past.length > 0}>
				<Button
					variant='secondary'
					size='sm'
					disabled={searching()}
					onClick={() => void search()}
				>
					{searching() ? 'Trying earlier versions…' : 'Find the edit that broke it'}
				</Button>
			</Show>
			<Show when={problem()}>
				{(text) => <pre class='console-pre tests-error'>{text()}</pre>}
			</Show>
			<Show when={found()?.kind === 'always'}>
				<p class='console-muted'>
					It already failed before the first edit since you opened the addon.
				</p>
			</Show>
			<Show when={edits()}>
				{(shown) => (
					<>
						<p>
							{shown().steps.length === 1
								? 'This edit broke it: '
								: `One of these ${shown().steps.length} edits broke it. The versions between them fail in other ways: `}
							{shown()
								.steps.map(({ label, at }) => `${label} at ${TIME.format(at)}`)
								.join(', ')}
						</p>
						<For each={changesOf(shown().before, shown().after)}>
							{({ path, lines }) => (
								<pre class='console-pre'>
									{[
										path,
										...lines.map(
											({ change, text }) => `${SIGNS[change] ?? ''}${text}`,
										),
									].join('\n')}
								</pre>
							)}
						</For>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => {
								props.session.travel(shown().back);
								setFound(undefined);
							}}
						>
							Go back to before it
						</Button>
					</>
				)}
			</Show>
		</div>
	);
}
