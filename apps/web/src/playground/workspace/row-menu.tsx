import { Menu, MenuContent, MenuItem, MenuTrigger } from '@ui-sdk/solid/menu';
import { For } from 'solid-js';

import { DotsIcon } from '~/ui/icons';

export type RowAction = { label: string; run: () => void; danger?: boolean };
type RowMenuProps = { label: string; actions: RowAction[] };

/**
 * The `⋯` menu on a sidebar row.
 * @param props The trigger's accessible name and the row's actions.
 * @returns The menu.
 */
export function RowMenu(props: RowMenuProps) {
	return (
		<Menu>
			<MenuTrigger
				class='ws-row-menu'
				aria-label={props.label}
				onClick={(event) => event.stopPropagation()}
			>
				<DotsIcon />
			</MenuTrigger>
			<MenuContent class='ws-menu' side='bottom' align='end' sideOffset={4}>
				<For each={props.actions}>
					{(action) => (
						<MenuItem
							data-danger={action.danger ? '' : undefined}
							onSelect={action.run}
						>
							{action.label}
						</MenuItem>
					)}
				</For>
			</MenuContent>
		</Menu>
	);
}
