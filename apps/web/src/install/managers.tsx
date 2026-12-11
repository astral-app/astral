import { Menu, MenuContent, MenuItem, MenuTrigger } from '@ui-sdk/solid/menu';
import { For, Show } from 'solid-js';

import { ChevronRightIcon } from '~/ui/icons';

import type { Managers } from './packages';

type ManagersButtonProps = { managers: Managers };

/**
 * Opens an app with astral's source filled in: one app is a button, several share a menu.
 * @param props The menu's label and its apps.
 * @returns The button or menu.
 */
export function ManagersButton(props: ManagersButtonProps) {
	const only = () => (props.managers.apps.length === 1 ? props.managers.apps[0] : undefined);

	return (
		<Show
			when={only()}
			fallback={
				<Menu>
					<MenuTrigger
						class='pkg-dl pkg-managers'
						data-variant='secondary'
						data-size='sm'
					>
						<span>{props.managers.label}</span>
						<ChevronRightIcon class='pkg-chevron' />
					</MenuTrigger>
					<MenuContent side='bottom' align='start' sideOffset={8} class='pkg-menu'>
						<For each={props.managers.apps}>
							{(app) => (
								<MenuItem
									render={(itemProps) => <a {...itemProps} href={app.href} />}
								>
									<img class='pkg-app-icon' src={app.icon} alt='' />
									<span>Add to {app.name}</span>
								</MenuItem>
							)}
						</For>
					</MenuContent>
				</Menu>
			}
		>
			{(app) => (
				<a class='pkg-dl' href={app().href} data-variant='secondary' data-size='sm'>
					<img class='pkg-app-icon' src={app().icon} alt='' />
					<span>Add to {app().name}</span>
				</a>
			)}
		</Show>
	);
}
