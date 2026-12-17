import './breadcrumb.css';

import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';

import type { Studio } from '~/playground/studio';
import type { Workspace } from '~/playground/workspace/workspace';

import { draftKind } from './actions';
import { Finder } from './finder';
import { KindIcon } from './kind-icon';
import { kindEntry } from './kinds';

type BreadcrumbProps = {
	workspace: Workspace;
	studio: Studio;
	/** Opens the popover from outside, like ⌘P. */
	open: boolean;
	onOpenChange: (open: boolean) => void;
};

/**
 * "project / addon ▾" in the top bar, opening a popover that finds and switches addons of every kind.
 * @param props The workspace, the studio, and the popover's open state.
 * @returns The breadcrumb.
 */
export function Breadcrumb(props: BreadcrumbProps) {
	const kind = () => kindEntry(props.studio.mode);
	const folder = () =>
		props.workspace.projects.currentProject?.name ?? draftKind(props.workspace);

	return (
		<Popover open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<PopoverTrigger
				class='pg-project-button sw-crumb'
				aria-label={`${props.workspace.title}, ${kind().label} in ${folder()}. Switch addon`}
			>
				<KindIcon kind={props.studio.mode} class='sw-kind' />
				<span class='sw-folder'>{folder()}</span>
				<span class='sw-slash' aria-hidden='true'>
					/
				</span>
				<span class='pg-project-name'>{props.workspace.title}</span>
				<svg class='pg-caret' viewBox='0 0 16 16' aria-hidden='true'>
					<path d='M4 6l4 4 4-4' />
				</svg>
			</PopoverTrigger>
			<PopoverContent
				class='sw-pop'
				side='bottom'
				align='start'
				sideOffset={6}
				initialFocus='.fc-input'
			>
				<Finder workspace={props.workspace} done={() => props.onOpenChange(false)} />
			</PopoverContent>
		</Popover>
	);
}
