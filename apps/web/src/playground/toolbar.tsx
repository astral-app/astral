import { Link } from '@tanstack/solid-router';
import { Show, createMemo } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { Button, Tooltip } from '~/ui';
import { assets } from '~/site/data';

import type { Workspace } from './workspace/workspace';
import type { Studio } from './studio';

import { ActionsMenu, createHint, type Action } from './commands';
import { projectKind, projectName } from './variants/files';
import { Account } from './account';
import { KEYS } from './keys';

export type ToolbarProps = {
	studio: Studio;
	workspace: Workspace;
	actions: Action[];
	openProject: () => void;
	exportAddon: () => void;
	/** Replaces the project button, for layouts that name the file their own way. */
	title?: () => JSX.Element;
	/** Shows the account after `⋯`, for layouts with no sidebar to hold it. */
	account?: boolean;
};

/**
 * The playground's one bar: the way home, the project, and Export for themes and packs. Plugins save
 * and run on every edit, so everything else is in the `⋯` menu and the ⌘K command menu.
 * @param props The studio and workspace, every action, and the ones the bar shows.
 * @returns The bar.
 */
export function Toolbar(props: ToolbarProps) {
	const hint = createHint();
	const isPlugin = () => props.studio.mode === 'plugin';
	const kind = createMemo(() => projectKind(props.studio));
	const name = createMemo(() => projectName(props.studio, props.workspace));

	return (
		<header class='pg-bar'>
			<Link to='/' class='pg-home' aria-label='astral home'>
				<img src={assets.logo} alt='' width='22' height='22' />
			</Link>
			<Show
				when={props.title}
				fallback={
					<Tooltip
						class='pg-project-button'
						label={hint('Project', KEYS.project)}
						side='bottom'
						aria-label={`Project: ${name()}, ${kind()}`}
						onClick={() => props.openProject()}
					>
						<span class='pg-project-name'>{name() || 'Untitled'}</span>
						<span class='pg-project-kind'>{kind()}</span>
						<svg class='pg-caret' viewBox='0 0 16 16' aria-hidden='true'>
							<path d='M4 6l4 4 4-4' />
						</svg>
					</Tooltip>
				}
			>
				{(title) => title()()}
			</Show>

			<div class='pg-bar-actions'>
				<Show when={!isPlugin()}>
					<Button
						variant='secondary'
						size='sm'
						class='pg-btn'
						onClick={() => props.exportAddon()}
					>
						Export
					</Button>
				</Show>
				<ActionsMenu label='More actions' actions={props.actions} />
				<Show when={props.account}>
					<Account workspace={props.workspace} place='bar' />
				</Show>
			</div>
		</header>
	);
}
