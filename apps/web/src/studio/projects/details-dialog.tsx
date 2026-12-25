import {
	Dialog,
	DialogBackdrop,
	DialogClose,
	DialogContent,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show } from 'solid-js';

import type { Session } from '~/studio/session';
import type { Studio } from '~/studio/studio';
import { edit, type Editable } from '~/studio/builders/editable';
import type { Workspace } from '~/studio/workspace/workspace';

import { draftKind } from './actions';
import { kindEntry } from './kinds';
import { PluginFields } from './plugin-fields';

type DetailsDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	studio: Studio;
	workspace: Workspace;
};
type TextKey = 'version' | 'description';

const FIELDS: { key: TextKey; label: string }[] = [
	{ key: 'version', label: 'Version' },
	{ key: 'description', label: 'Description' },
];

/**
 * The open addon's name, project, and what its manifest says about it.
 * @param props Whether it's open, and the studio and workspace it edits.
 * @returns The dialog.
 */
export function DetailsDialog(props: DetailsDialogProps) {
	const kind = () => kindEntry(props.studio.mode);
	const addon = (): Editable | undefined => {
		const mode = props.studio.mode;

		return mode === 'plugin' ? undefined : props.studio.addon(mode);
	};
	const projects = () => props.workspace.projects;

	function move(project: string) {
		const open = projects().open;

		if (open) {
			projects().moveAddon(open, project);
		}
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-project'>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>{kind().label} details</DialogTitle>
				</header>
				<div class='pg-fields'>
					<label class='pg-field'>
						<span class='pg-field-label'>Name</span>
						<input
							class='pg-input'
							value={props.workspace.title}
							onChange={(event) => props.workspace.rename(event.currentTarget.value)}
						/>
					</label>
					<label class='pg-field'>
						<span class='pg-field-label'>Project</span>
						<Show
							when={projects().open}
							fallback={
								<span class='pg-start-text'>
									{draftKind(props.workspace)}: saved to a project on its first
									edit.
								</span>
							}
						>
							{(open) => (
								<select
									class='pg-input'
									value={open().project}
									onChange={(event) => move(event.currentTarget.value)}
								>
									<For each={projects().projects}>
										{(option) => (
											<option value={option.id}>{option.name}</option>
										)}
									</For>
								</select>
							)}
						</Show>
					</label>
					<Show when={props.studio.mode === 'plugin'}>
						<PluginFields session={props.session} title={props.workspace.title} />
					</Show>
					<Show when={addon()}>
						{(current) => (
							<For each={FIELDS}>
								{(field) => (
									<label class='pg-field'>
										<span class='pg-field-label'>{field.label}</span>
										<input
											class='pg-input'
											value={current()[field.key]}
											onInput={(event) =>
												edit(
													current(),
													(draft) =>
														(draft[field.key] =
															event.currentTarget.value),
												)
											}
										/>
									</label>
								)}
							</For>
						)}
					</Show>
				</div>
				<footer class='pg-project-foot'>
					<DialogClose data-variant='primary' data-size='sm' class='pg-btn'>
						Done
					</DialogClose>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
