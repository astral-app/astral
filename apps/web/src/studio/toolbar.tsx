import { Link } from '@tanstack/solid-router';
import { Show } from 'solid-js';

import { assets } from '~/site/data';
import { Button, Tooltip } from '~/ui';
import { SidebarIcon } from '~/ui/icons';

import { Account } from './account';
import { ActionsMenu, createHint, type Action } from './commands';
import { KEYS } from './keys';
import { Breadcrumb } from './projects/breadcrumb';
import { SoundButton } from './sound/sound-button';
import type { Studio } from './studio';
import type { Workspace } from './workspace/workspace';

export type ToolbarProps = {
	studio: Studio;
	workspace: Workspace;
	actions: Action[];
	exportAddon: () => void;
	quiet: boolean;
	finding: boolean;
	onFindingChange: (finding: boolean) => void;
};

/**
 * The studio's one bar: the way home, the open addon and its project, and Export. Everything else is
 * in the projects beside the editor, the `⋯` menu and the ⌘K command menu.
 * @param props The studio and workspace, every action, and whether the addon finder is open.
 * @returns The bar.
 */
export function Toolbar(props: ToolbarProps) {
	const hint = createHint();

	return (
		<header class='pg-bar'>
			<Link to='/' class='pg-home' aria-label='astral home'>
				<img src={assets.logo} alt='' width='22' height='22' />
			</Link>
			<Show when={!props.workspace.sidebar}>
				<Tooltip
					class='pg-icon-button'
					label={hint('Show projects', KEYS.sidebar)}
					side='bottom'
					aria-label='Show projects'
					onClick={() => props.workspace.toggleSidebar()}
				>
					<SidebarIcon />
				</Tooltip>
			</Show>
			<Breadcrumb
				workspace={props.workspace}
				studio={props.studio}
				open={props.finding}
				onOpenChange={props.onFindingChange}
			/>

			<div class='pg-bar-actions'>
				<Show when={!props.quiet}>
					<SoundButton />
				</Show>
				<Button
					variant='secondary'
					size='sm'
					class='pg-btn'
					onClick={() => props.exportAddon()}
				>
					Export
				</Button>
				<ActionsMenu label='More actions' actions={props.actions} />
				<Show when={!props.workspace.sidebar}>
					<Account workspace={props.workspace} place='bar' />
				</Show>
			</div>
		</header>
	);
}
