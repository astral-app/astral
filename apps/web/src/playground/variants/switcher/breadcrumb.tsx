import './switcher.css';

import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { Show } from 'solid-js';

import { draftKind, projectKind, projectName } from '~/playground/variants/files';
import type { Workspace } from '~/playground/workspace/workspace';
import { FileCommand } from '~/playground/variants/file-command';
import type { Studio } from '~/playground/studio';

type BreadcrumbProps = {
	workspace: Workspace;
	studio: Studio;
	openProject: () => void;
	/** Opens the popover from outside, like ⌘P. */
	open: boolean;
	onOpenChange: (open: boolean) => void;
};

/** The caret after the file name. */
function Caret() {
	return (
		<svg class='pg-caret' viewBox='0 0 16 16' aria-hidden='true'>
			<path d='M4 6l4 4 4-4' />
		</svg>
	);
}

/**
 * Variant 2: "collection / plugin ▾" in the top bar, opening a popover that finds and switches plugins.
 * Themes and packs have one file, so their crumb opens the project dialog instead.
 * @param props The workspace and studio, how to open the project dialog, and the popover's open state.
 * @returns The breadcrumb.
 */
export function Breadcrumb(props: BreadcrumbProps) {
	const folder = () =>
		props.studio.mode === 'plugin'
			? (props.workspace.collections.currentCollection?.name ?? draftKind(props.workspace))
			: projectKind(props.studio);

	return (
		<div class='sw-crumb'>
			<button type='button' class='sw-folder' onClick={() => props.openProject()}>
				{folder()}
			</button>
			<span class='sw-slash' aria-hidden='true'>
				/
			</span>
			<Show
				when={props.studio.mode === 'plugin'}
				fallback={
					<button
						type='button'
						class='pg-project-button sw-file'
						onClick={() => props.openProject()}
					>
						<span class='pg-project-name'>
							{projectName(props.studio, props.workspace)}
						</span>
						<Caret />
					</button>
				}
			>
				<Popover open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
					<PopoverTrigger class='pg-project-button sw-file' aria-label='Switch plugin'>
						<span class='pg-project-name'>{props.workspace.title}</span>
						<Caret />
					</PopoverTrigger>
					<PopoverContent
						class='sw-pop'
						side='bottom'
						align='start'
						sideOffset={6}
						initialFocus='.fc-input'
					>
						<FileCommand
							workspace={props.workspace}
							done={() => props.onOpenChange(false)}
						/>
					</PopoverContent>
				</Popover>
			</Show>
		</div>
	);
}
