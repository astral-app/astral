import './quick.css';

import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { Show } from 'solid-js';

import { projectKind, projectName } from '~/playground/variants/files';
import type { Workspace } from '~/playground/workspace/workspace';
import { FileCommand } from '~/playground/variants/file-command';
import type { Studio } from '~/playground/studio';
import { Kbd } from '~/playground/commands';
import { KEYS } from '~/playground/keys';

type QuickOpenProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	workspace: Workspace;
};
type QuickTitleProps = {
	workspace: Workspace;
	studio: Studio;
	openFiles: () => void;
	openProject: () => void;
};

/**
 * Variant 3's ⌘P palette: find a plugin and open it, or start or import one.
 * @param props Whether it's open, how to close it, and the workspace.
 * @returns The dialog.
 */
export function QuickOpen(props: QuickOpenProps) {
	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-command qo' initialFocus='.fc-input'>
				<DialogTitle class='pg-sr'>Open a plugin</DialogTitle>
				<FileCommand workspace={props.workspace} done={() => props.onOpenChange(false)} />
			</DialogContent>
		</Dialog>
	);
}

/**
 * Variant 3's top bar title: the file's name, and the ⌘P hint that opens the palette.
 * @param props The workspace and studio, and how to open the palette or the project dialog.
 * @returns The title.
 */
export function QuickTitle(props: QuickTitleProps) {
	const plugin = () => props.studio.mode === 'plugin';

	return (
		<div class='qo-title'>
			<button
				type='button'
				class='pg-project-button'
				onClick={() => (plugin() ? props.openFiles() : props.openProject())}
			>
				<span class='pg-project-name'>{projectName(props.studio, props.workspace)}</span>
				<Show when={!plugin()}>
					<span class='pg-state'>{projectKind(props.studio)}</span>
				</Show>
				<Show when={plugin()}>
					<Kbd keys={KEYS.quickOpen} />
				</Show>
			</button>
		</div>
	);
}
