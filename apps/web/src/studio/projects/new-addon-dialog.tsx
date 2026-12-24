import './new-addon-dialog.css';

import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';

import type { AddonKind } from '~/addons/types';
import { exampleDescriptions, examples } from '~/studio/examples';
import { lessonIn, lessons, lessonStart } from '~/studio/lessons/lessons';
import { BUILT_IN_THEMES } from '~/studio/studio';
import type { Workspace } from '~/studio/workspace/workspace';
import { Button } from '~/ui';

import { KINDS, kindEntry } from './kinds';

type NewAddonDialogProps = { workspace: Workspace };
type Start = { id: string; name: string; text?: string; remix?: string };
type Listed = { id: string; kind: AddonKind; name: string; description?: string };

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
				id: lessonStart(id),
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

const REMIX = 'remix:';
const SEARCHABLE = 12;

function remixesFor(kind: AddonKind, listed: Listed[]): Start[] {
	return listed
		.filter((addon) => addon.kind === kind && !BUILT_IN_THEMES.some((id) => id === addon.id))
		.map(({ id, name, description }) => ({
			id: `${REMIX}${id}`,
			name,
			text: description,
			remix: id,
		}))
		.sort((first, second) => first.name.localeCompare(second.name));
}

function matching(starts: Start[], search: string): Start[] {
	const words = search.toLowerCase().split(/\s+/).filter(Boolean);

	return starts.filter(({ name, text }) => {
		const read = `${name} ${text ?? ''}`.toLowerCase();

		return words.every((word) => read.includes(word));
	});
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
	const [search, setSearch] = createSignal('');
	const [listed, setListed] = createSignal<Listed[]>([]);
	const blanks = createMemo(() => startsFor(kind()));
	const remixes = createMemo(() => remixesFor(kind(), listed()));
	const starts = createMemo(() => [
		...(blanks().length === 0 && remixes().length > 0 ? [BLANK] : blanks()),
		...remixes(),
	]);
	const found = createMemo(() => {
		const shown = matching(starts(), search());

		return [
			{ title: 'Start from', entries: shown.filter((entry) => !entry.remix) },
			{ title: 'Remix from the marketplace', entries: shown.filter((entry) => entry.remix) },
		].filter((group) => group.entries.length > 0);
	});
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
			setStart(request.start ?? '');
			setSearch('');
			void import('virtual:astral-addons/remix').then((remix) => setListed(remix.listed));
		},
	);

	function pickKind(next: AddonKind) {
		setKind(next);
		setStart('');
		setSearch('');
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();

		const lesson = lessonIn(start());

		if (lesson) {
			void props.workspace.startLesson(lesson, project(), name().trim());

			return;
		}

		void props.workspace.create({
			kind: kind(),
			name: name().trim(),
			project: project(),
			start: start(),
			remix: starts().find((entry) => entry.id === start())?.remix,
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
						<section class='na-from' aria-label='Start from'>
							<Show when={starts().length > SEARCHABLE}>
								<input
									class='pg-input'
									type='search'
									value={search()}
									placeholder='Search examples and the marketplace'
									aria-label='Search what to start from'
									autocomplete='off'
									onInput={(event) => setSearch(event.currentTarget.value)}
								/>
							</Show>
							<div class='na-starts' role='radiogroup' aria-label='Start from'>
								<For
									each={found()}
									fallback={<p class='pg-start-text'>Nothing matches.</p>}
								>
									{(group) => (
										<>
											<h3 class='pg-section-label'>{group.title}</h3>
											<div class='pg-starts'>
												<For each={group.entries}>
													{(entry) => (
														<button
															type='button'
															role='radio'
															class='pg-start'
															aria-checked={
																start() === entry.id
																	? 'true'
																	: 'false'
															}
															onClick={() => setStart(entry.id)}
														>
															<span class='pg-start-name'>
																{entry.name}
															</span>
															<Show when={entry.text}>
																<span class='pg-start-text'>
																	{entry.text}
																</span>
															</Show>
														</button>
													)}
												</For>
											</div>
										</>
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
