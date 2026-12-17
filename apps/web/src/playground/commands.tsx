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
	MenuSub,
	MenuSubContent,
	MenuSubTrigger,
	MenuTrigger,
} from '@ui-sdk/solid/menu';
import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from '@ui-sdk/solid/dialog';
import { createFormatForDisplay } from '@tanstack/solid-hotkeys';
import { For, Show, createMemo } from 'solid-js';

import { ChevronRightIcon, DotsIcon, type Icon } from '~/ui/icons';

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
	/** Why it can't be used now; the row stays, greyed out, so every menu lists the same actions. */
	unavailable?: string;
	/** Opens a submenu of these instead of running. */
	choices?: Action[];
	run: () => void;
};

type ActionGroup = { name: string; actions: Action[] };
type KbdProps = { keys: Hotkey };
type ActionItemProps = { action: Action };
type ActionListProps = { actions: Action[]; labelled?: boolean };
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

/** The picture and words of an action, the same in every menu. */
function ActionLabel(props: ActionItemProps) {
	return (
		<>
			<props.action.icon />
			<span class='pg-actions-text'>{props.action.label}</span>
			<Show when={props.action.keys}>{(keys) => <Kbd keys={keys()} />}</Show>
		</>
	);
}

/** One action in a menu, or a submenu when it has choices. */
function ActionItem(props: ActionItemProps) {
	return (
		<Show
			when={props.action.choices}
			fallback={
				<MenuItem
					disabled={props.action.unavailable !== undefined}
					title={props.action.unavailable}
					data-danger={props.action.danger ? '' : undefined}
					onSelect={() => props.action.run()}
				>
					<ActionLabel action={props.action} />
				</MenuItem>
			}
		>
			{(choices) => (
				<MenuSub>
					<MenuSubTrigger
						data-slot='menu-item'
						disabled={props.action.unavailable !== undefined}
						title={props.action.unavailable}
					>
						<ActionLabel action={props.action} />
						<ChevronRightIcon />
					</MenuSubTrigger>
					<MenuSubContent class='pg-actions'>
						<For each={choices()}>{(choice) => <ActionItem action={choice} />}</For>
					</MenuSubContent>
				</MenuSub>
			)}
		</Show>
	);
}

/**
 * Actions as the rows of a menu, grouped, each with its shortcut.
 * @param props The actions, and whether each group shows its name.
 * @returns The rows, to put in a menu's content.
 */
export function ActionList(props: ActionListProps) {
	const groups = createMemo(() => grouped(props.actions));

	return (
		<For each={groups()}>
			{(group, index) => (
				<>
					<Show when={index() > 0}>
						<MenuSeparator />
					</Show>
					<MenuGroup>
						<Show when={props.labelled}>
							<MenuGroupLabel class='pg-actions-label'>{group.name}</MenuGroupLabel>
						</Show>
						<For each={group.actions}>{(action) => <ActionItem action={action} />}</For>
					</MenuGroup>
				</>
			)}
		</For>
	);
}

/**
 * The `⋯` menu in the top bar: every action that isn't on screen, grouped, each with its shortcut.
 * @param props The actions and the trigger's accessible name.
 * @returns The menu.
 */
export function ActionsMenu(props: ActionsMenuProps) {
	return (
		<Menu>
			<MenuTrigger class='pg-icon-button' aria-label={props.label}>
				<DotsIcon />
			</MenuTrigger>
			<MenuContent class='pg-actions' side='bottom' align='end' sideOffset={6}>
				<ActionList actions={props.actions} labelled />
			</MenuContent>
		</Menu>
	);
}

/**
 * Actions without submenus or greyed-out rows, for lists that search them.
 * @param actions The actions.
 * @returns Every action that runs, a submenu's named after it.
 */
function searchable(actions: Action[]): Action[] {
	return actions
		.filter((action) => action.unavailable === undefined)
		.flatMap((action) =>
			action.choices
				? searchable(action.choices).map((choice) => ({
						...choice,
						id: `${action.id}-${choice.id}`,
						group: action.group,
						label: `${action.label}: ${choice.label}`,
					}))
				: [action],
		);
}

/**
 * The ⌘K command menu: search every action and run one with Enter.
 * @param props Whether it's open, the actions, and how to close it.
 * @returns The dialog.
 */
export function CommandMenu(props: CommandMenuProps) {
	const actions = createMemo(() => searchable(props.actions));
	const groups = createMemo(() => grouped(actions()));

	function act(value: string) {
		const action = actions().find((entry) => entry.id === value);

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
