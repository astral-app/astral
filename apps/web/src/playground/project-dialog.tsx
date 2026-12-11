import {
	Dialog,
	DialogBackdrop,
	DialogClose,
	DialogContent,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Match, Show, Switch, createMemo } from 'solid-js';

import type { Workspace } from './workspace/workspace';

import { BUILT_IN_THEMES, MODES, type Mode, type Studio } from './studio';
import { exampleDescriptions, examples } from './examples';
import { edit, type Editable } from './studio/editable';
import { Kbd } from './commands';
import { KEYS } from './keys';

export type ProjectDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	studio: Studio;
	workspace: Workspace;
	pickExample: (name: string) => void;
	pickTheme: (id: string) => void;
};

type Start = { name: string; description?: string; pick: () => void };
type DetailFieldsProps = { addon: Editable };
type TextKey = 'name' | 'version' | 'description';

/** One line on what each kind of project makes. */
const DESCRIPTIONS: Record<Mode, string> = {
	plugin: 'Change how Discord behaves.',
	theme: 'Recolour Discord.',
	'icon-pack': "Replace Discord's icons.",
	'font-pack': "Replace Discord's fonts.",
	'emoji-pack': "Replace Discord's emoji.",
};

const FIELDS: { key: TextKey; label: string }[] = [
	{ key: 'name', label: 'Name' },
	{ key: 'version', label: 'Version' },
	{ key: 'description', label: 'Description' },
];

/**
 * The name, version and description of a theme, icon pack or font pack.
 * @param props The addon being built.
 * @returns The fields.
 */
function DetailFields(props: DetailFieldsProps) {
	return (
		<For each={FIELDS}>
			{(field) => (
				<label class='pg-field'>
					<span class='pg-field-label'>{field.label}</span>
					<input
						class='pg-input'
						value={props.addon[field.key]}
						onInput={(event) =>
							edit(
								props.addon,
								(addon) => (addon[field.key] = event.currentTarget.value),
							)
						}
					/>
				</label>
			)}
		</For>
	);
}

/**
 * The project dialog: what kind of addon this is, what it starts from, and its name and details.
 * @param props Whether it's open, the studio and workspace it edits, and how to load a starting point.
 * @returns The dialog.
 */
export function ProjectDialog(props: ProjectDialogProps) {
	const addon = createMemo<Editable | undefined>(() => {
		const mode = props.studio.mode;

		if (mode === 'theme') {
			return props.studio.theme;
		}

		if (mode === 'icon-pack') {
			return props.studio.iconPack;
		}

		if (mode === 'font-pack') {
			return props.studio.fontPack;
		}

		return mode === 'emoji-pack' ? props.studio.emojiPack : undefined;
	});
	const starts = createMemo<Start[]>(() => {
		if (props.studio.mode === 'plugin') {
			return Object.keys(examples).map((name) => ({
				name,
				description: exampleDescriptions[name],
				pick: () => props.pickExample(name),
			}));
		}

		if (props.studio.mode === 'theme') {
			return BUILT_IN_THEMES.map((id) => ({ name: id, pick: () => props.pickTheme(id) }));
		}

		return [];
	});

	function start(entry: Start) {
		props.onOpenChange(false);
		// Let this dialog close first, so whatever the pick opens gets focus.
		setTimeout(() => entry.pick(), 0);
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-project'>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>Project</DialogTitle>
					<Kbd keys={KEYS.project} />
				</header>

				<section class='pg-project-section' aria-label='Type'>
					<h3 class='pg-section-label'>Type</h3>
					<div class='pg-types' role='radiogroup' aria-label='Project type'>
						<For each={MODES}>
							{(entry) => (
								<button
									type='button'
									role='radio'
									class='pg-type'
									aria-checked={
										props.studio.mode === entry.mode ? 'true' : 'false'
									}
									onClick={() => (props.studio.mode = entry.mode)}
								>
									<span class='pg-type-name'>{entry.label}</span>
									<span class='pg-type-text'>{DESCRIPTIONS[entry.mode]}</span>
								</button>
							)}
						</For>
					</div>
				</section>

				<section class='pg-project-section' aria-label='Details'>
					<h3 class='pg-section-label'>Details</h3>
					<div class='pg-fields'>
						<Switch>
							<Match when={addon()}>
								{(current) => <DetailFields addon={current()} />}
							</Match>
							<Match when={props.studio.mode === 'plugin'}>
								<label class='pg-field'>
									<span class='pg-field-label'>Name</span>
									<input
										class='pg-input'
										value={props.workspace.title}
										onChange={(event) =>
											props.workspace.rename(event.currentTarget.value)
										}
									/>
								</label>
							</Match>
						</Switch>
					</div>
				</section>

				<Show when={starts().length > 0}>
					<section class='pg-project-section' aria-label='Start from'>
						<h3 class='pg-section-label'>Start from</h3>
						<ul class='pg-starts'>
							<For each={starts()}>
								{(entry) => (
									<li>
										<button
											type='button'
											class='pg-start'
											onClick={() => start(entry)}
										>
											<span class='pg-start-name'>{entry.name}</span>
											<Show when={entry.description}>
												<span class='pg-start-text'>
													{entry.description}
												</span>
											</Show>
										</button>
									</li>
								)}
							</For>
						</ul>
					</section>
				</Show>

				<footer class='pg-project-foot'>
					<DialogClose data-variant='primary' data-size='sm' class='pg-btn'>
						Done
					</DialogClose>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
