import './new-addon-dialog.css';

import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';

import type { AddonKind } from '~/addons/types';
import { exampleDescriptions, examples } from '~/studio/examples';
import { lessons } from '~/studio/lessons/lessons';
import { BUILT_IN_THEMES } from '~/studio/studio';
import type { Workspace } from '~/studio/workspace/workspace';
import { Button } from '~/ui';

import { KINDS, kindEntry } from './kinds';

type NewAddonDialogProps = { workspace: Workspace };
type Start = { id: string; name: string; text?: string };

const LESSON = 'lesson:';
const BLANK: Start = { id: '', name: 'Blank', text: 'Start from nothing.' };

const THEME_NAMES: Record<string, string> = {
	astral: 'astral',
	ember: 'Ember',
	mana: 'Mana',
	soft: 'Soft',
};

function startsFor(kind: AddonKind): Start[] {
	if (kind === 'plugin') {
		return [
			BLANK,
			...lessons.map(({ id, title, summary }) => ({
				id: `${LESSON}${id}`,
				name: title,
				text: `Lesson: ${summary}`,
			})),
			...Object.keys(examples).map((name) => ({
				id: name,
				name,
				text: exampleDescriptions[name],
			})),
		];
	}

	return kind === 'theme'
		? [BLANK, ...BUILT_IN_THEMES.map((id) => ({ id, name: THEME_NAMES[id] }))]
		: [];
}

/**
 * Asks what a new addon is, what it's called, which project it goes in and what it starts from.
 * @param props The workspace, which opens the dialog and makes the addon.
 * @returns The dialog.
 */
export function NewAddonDialog(props: NewAddonDialogProps) {
	const [kind, setKind] = createSignal<AddonKind>('plugin');
	const [typed, setTyped] = createSignal('');
	const [project, setProject] = createSignal('');
	const [start, setStart] = createSignal('');
	const starts = createMemo(() => startsFor(kind()));
	const name = () =>
		typed() ||
		(start() && starts().find((entry) => entry.id === start())?.name) ||
		kindEntry(kind()).name;

	createEffect(
		() => props.workspace.creating,
		(request) => {
			if (!request) {
				return;
			}

			setKind(request.kind ?? 'plugin');
			setProject(request.project ?? props.workspace.projects.home().id);
			setTyped('');
			setStart('');
		},
	);

	function pickKind(next: AddonKind) {
		setKind(next);
		setStart('');
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();

		if (start().startsWith(LESSON)) {
			void props.workspace.startLesson(
				start().slice(LESSON.length),
				project(),
				name().trim(),
			);

			return;
		}

		void props.workspace.create({
			kind: kind(),
			name: name().trim(),
			project: project(),
			start: start(),
		});
	}

	return (
		<Dialog
			open={props.workspace.creating !== null}
			onOpenChange={(open) => {
				if (!open) {
					props.workspace.creating = null;
				}
			}}
		>
			<DialogBackdrop />
			<DialogContent class='pg-project' initialFocus='.na-name'>
				<DialogTitle class='pg-project-title'>New addon</DialogTitle>
				<form class='na-form' onSubmit={submit}>
					<div class='pg-types na-kinds' role='radiogroup' aria-label='Type'>
						<For each={KINDS}>
							{(entry) => (
								<button
									type='button'
									role='radio'
									class='pg-type'
									aria-checked={kind() === entry.kind ? 'true' : 'false'}
									onClick={() => pickKind(entry.kind)}
								>
									<entry.icon class='na-icon' />
									<span class='pg-type-name'>{entry.label}</span>
									<span class='pg-type-text'>{entry.text}</span>
								</button>
							)}
						</For>
					</div>
					<div class='pg-fields'>
						<label class='pg-field'>
							<span class='pg-field-label'>Name</span>
							<input
								class='pg-input na-name'
								value={typed()}
								placeholder={name()}
								autocomplete='off'
								spellcheck={false}
								onInput={(event) => setTyped(event.currentTarget.value)}
							/>
						</label>
						<label class='pg-field'>
							<span class='pg-field-label'>Project</span>
							<select
								class='pg-input'
								value={project()}
								onChange={(event) => setProject(event.currentTarget.value)}
							>
								<For each={props.workspace.projects.projects}>
									{(option) => <option value={option.id}>{option.name}</option>}
								</For>
							</select>
						</label>
					</div>
					<Show when={starts().length > 0}>
						<section aria-label='Start from'>
							<h3 class='pg-section-label'>Start from</h3>
							<div
								class='pg-starts na-starts'
								role='radiogroup'
								aria-label='Start from'
							>
								<For each={starts()}>
									{(entry) => (
										<button
											type='button'
											role='radio'
											class='pg-start'
											aria-checked={start() === entry.id ? 'true' : 'false'}
											onClick={() => setStart(entry.id)}
										>
											<span class='pg-start-name'>{entry.name}</span>
											<Show when={entry.text}>
												<span class='pg-start-text'>{entry.text}</span>
											</Show>
										</button>
									)}
								</For>
							</div>
						</section>
					</Show>
					<footer class='pg-project-foot na-foot'>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => (props.workspace.creating = null)}
						>
							Cancel
						</Button>
						<Button variant='primary' size='sm' type='submit'>
							Create
						</Button>
					</footer>
				</form>
			</DialogContent>
		</Dialog>
	);
}
