import {
	Command,
	CommandEmpty,
	CommandGroup,
	CommandGroupLabel,
	CommandInput,
	CommandItem,
	CommandItemText,
	CommandList,
} from '@ui-sdk/solid/command';
import {
	Menu,
	MenuContent,
	MenuGroup,
	MenuGroupLabel,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
} from '@ui-sdk/solid/menu';
import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { createFormatForDisplay } from '@tanstack/solid-hotkeys';
import { For, Show, createMemo } from 'solid-js';

import { DotsIcon, type Icon } from '~/ui/icons';

import type { Hotkey } from './keys';

/** Something the playground can do, listed in the actions menu and the command menu. */
export type Action = {
	id: string;
	label: string;
	group: string;
	/** Leads the row in the ⋯ and ⌘K menus, so actions are told apart at a glance. */
	icon: Icon;
	keys?: Hotkey;
	danger?: boolean;
	run: () => void;
};

type ActionGroup = { name: string; actions: Action[] };
type KbdProps = { keys: Hotkey };
type ActionsMenuProps = { actions: Action[]; label: string };
type CommandMenuProps = {
	open: boolean;
	actions: Action[];
	onOpenChange: (open: boolean) => void;
};

/**
 * Splits actions into their groups, in the order each group first appears.
 * @param actions The actions.
 * @returns The groups.
 */
function grouped(actions: Action[]): ActionGroup[] {
	const groups = new Map<string, Action[]>();

	for (const action of actions) {
		groups.set(action.group, [...(groups.get(action.group) ?? []), action]);
	}

	return [...groups].map(([name, entries]) => ({ name, actions: entries }));
}

/**
 * A shortcut's keys, as this platform writes them: ⌘S on a Mac, Ctrl+S elsewhere.
 * @param props The shortcut.
 * @returns The key caps.
 */
export function Kbd(props: KbdProps) {
	const format = createFormatForDisplay();

	return <kbd class='pg-kbd'>{format(props.keys)}</kbd>;
}

/**
 * Tooltip text with a shortcut. Call in a component; the returned function takes a label and its keys.
 * @returns A function giving labels like "Run  ⌘↵".
 */
export function createHint() {
	const format = createFormatForDisplay();

	return function hint(label: string, keys: Hotkey) {
		return `${label}  ${format(keys)}`;
	};
}

/**
 * The `⋯` menu in the top bar: every action that isn't on screen, grouped, each with its shortcut.
 * @param props The actions and the trigger's accessible name.
 * @returns The menu.
 */
export function ActionsMenu(props: ActionsMenuProps) {
	const groups = createMemo(() => grouped(props.actions));

	return (
		<Menu>
			<MenuTrigger class='pg-icon-button' aria-label={props.label}>
				<DotsIcon />
			</MenuTrigger>
			<MenuContent class='pg-actions' side='bottom' align='end' sideOffset={6}>
				<For each={groups()}>
					{(group, index) => (
						<>
							<Show when={index() > 0}>
								<MenuSeparator />
							</Show>
							<MenuGroup>
								<MenuGroupLabel class='pg-actions-label'>
									{group.name}
								</MenuGroupLabel>
								<For each={group.actions}>
									{(action) => (
										<MenuItem
											data-danger={action.danger ? '' : undefined}
											onSelect={() => action.run()}
										>
											<action.icon />
											<span class='pg-actions-text'>{action.label}</span>
											<Show when={action.keys}>
												{(keys) => <Kbd keys={keys()} />}
											</Show>
										</MenuItem>
									)}
								</For>
							</MenuGroup>
						</>
					)}
				</For>
			</MenuContent>
		</Menu>
	);
}

/**
 * The ⌘K command menu: search every action and run one with Enter.
 * @param props Whether it's open, the actions, and how to close it.
 * @returns The dialog.
 */
export function CommandMenu(props: CommandMenuProps) {
	const groups = createMemo(() => grouped(props.actions));

	function act(value: string) {
		const action = props.actions.find((entry) => entry.id === value);

		props.onOpenChange(false);
		// Let the menu close first, so an action that opens a dialog doesn't fight it for focus.
		setTimeout(() => action?.run(), 0);
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-command' initialFocus='.pg-command-input'>
				<DialogTitle class='pg-sr'>Commands</DialogTitle>
				<Command class='pg-command-root' onAction={(value) => act(value)}>
					<CommandInput
						class='pg-command-input'
						aria-label='Search commands'
						placeholder='Search commands'
					/>
					<CommandList class='pg-command-list scroll-shade'>
						<For each={groups()}>
							{(group) => (
								<CommandGroup>
									<CommandGroupLabel class='pg-actions-label'>
										{group.name}
									</CommandGroupLabel>
									<For each={group.actions}>
										{(action) => (
											<CommandItem
												class='pg-command-item'
												value={action.id}
												label={action.label}
												keywords={[group.name]}
												data-danger={action.danger ? '' : undefined}
											>
												<action.icon />
												<CommandItemText />
												<Show when={action.keys}>
													{(keys) => <Kbd keys={keys()} />}
												</Show>
											</CommandItem>
										)}
									</For>
								</CommandGroup>
							)}
						</For>
					</CommandList>
					<CommandEmpty class='pg-command-empty'>No commands found.</CommandEmpty>
				</Command>
			</DialogContent>
		</Dialog>
	);
}
