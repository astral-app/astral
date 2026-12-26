import './account.css';

import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from '@ui-sdk/solid/menu';
import { Show } from 'solid-js';

import { DiscordIcon, RefreshIcon, SignInIcon, SignOutIcon, TrashIcon } from '~/ui/icons';
import type { CloudAccount, CloudStatus } from '~/studio/workspace/cloud';
import type { Workspace } from '~/studio/workspace/workspace';
import { Tooltip } from '~/ui';

import type { Action } from './commands';

type AccountProps = {
	workspace: Workspace;
	/** `bar` for the top bar's tertiary control, `tree` for variant 1's sidebar row. */
	place: 'bar' | 'tree';
};
type AvatarProps = { account: CloudAccount; class: string };

function clockTime(at: number): string {
	return new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
}

/**
 * Where sync got to, in a few words.
 * @param status The cloud's status.
 * @returns Like `Synced 14:32`, `Syncing…` or `Sync failed, next try 14:33`.
 */
export function syncLabel(status: CloudStatus): string {
	if (status.kind === 'syncing') {
		return 'Syncing…';
	}

	if (status.kind === 'failed') {
		return status.retryAt
			? `Sync failed, next try ${clockTime(status.retryAt)}`
			: 'Sync failed';
	}

	if (status.kind === 'synced') {
		return `Synced ${clockTime(status.at)}`;
	}

	return 'Not synced yet';
}

/** The muted word beside the name in variant 1's tree. */
function syncTag(status: CloudStatus): string {
	if (status.kind === 'syncing') {
		return 'syncing…';
	}

	return status.kind === 'failed' ? 'sync failed' : 'synced';
}

/** Why the last sync failed, or what it left out. */
function trouble(status: CloudStatus): string | undefined {
	if (status.kind === 'failed') {
		return status.message;
	}

	return status.kind === 'synced' ? status.note : undefined;
}

/**
 * The account's commands for the ⋯ and ⌘K menus: sign in while signed out, sync and sign out after.
 * @param workspace The workspace.
 * @returns The actions.
 */
export function accountActions(workspace: Workspace): Action[] {
	if (!workspace.cloud.account) {
		return [
			{
				id: 'sign-in',
				label: 'Sign in to sync',
				group: 'Account',
				icon: SignInIcon,
				run: () => workspace.signIn(),
			},
		];
	}

	return [
		{
			id: 'sync',
			label: 'Sync now',
			group: 'Account',
			icon: RefreshIcon,
			run: () => void workspace.cloud.sync(),
		},
		{
			id: 'sign-out',
			label: 'Sign out',
			group: 'Account',
			icon: SignOutIcon,
			run: () => void workspace.signOut(),
		},
	];
}

/**
 * The account's picture, or its initial on a wash when it has none.
 * @param props The account and the class to size it.
 * @returns The avatar.
 */
function Avatar(props: AvatarProps) {
	return (
		<Show
			when={props.account.image}
			fallback={
				<span class={`${props.class} pg-avatar-initial`} aria-hidden='true'>
					{props.account.name.slice(0, 1).toUpperCase()}
				</span>
			}
		>
			{(image) => <img class={props.class} src={image()} alt='' />}
		</Show>
	);
}

/**
 * The astral account: "Sign in" with the Discord mark while signed out, then the account and a menu to
 * check sync, sync now or sign out.
 * @param props The workspace, and whether it sits in the top bar or the tree.
 * @returns The control.
 */
export function Account(props: AccountProps) {
	const cloud = () => props.workspace.cloud;
	const bar = () => props.place === 'bar';

	return (
		<Show
			when={cloud().account}
			fallback={
				<Show
					when={bar()}
					fallback={
						<button
							type='button'
							class='tree-row tree-button tree-account'
							onClick={() => props.workspace.signIn()}
						>
							<DiscordIcon />
							<span class='tree-name'>Sign in to sync</span>
						</button>
					}
				>
					<Tooltip
						class='pg-sign-in'
						label='Sync your addons across browsers'
						side='bottom'
						onClick={() => props.workspace.signIn()}
					>
						<DiscordIcon />
						Sign in
					</Tooltip>
				</Show>
			}
		>
			{(account) => (
				<Menu>
					<Show
						when={bar()}
						fallback={
							<MenuTrigger class='tree-row tree-button tree-account'>
								<Avatar account={account()} class='tree-avatar' />
								<span class='tree-name'>{account().name}</span>
								<span class='tree-tag'>{syncTag(cloud().status)}</span>
							</MenuTrigger>
						}
					>
						<MenuTrigger
							class='pg-icon-button pg-account'
							aria-label={`${account().name}, ${syncLabel(cloud().status)}`}
						>
							<Avatar account={account()} class='pg-avatar' />
							<span class='pg-sync-dot' data-state={cloud().status.kind} />
						</MenuTrigger>
					</Show>
					<MenuContent
						class='pg-actions pg-account-menu'
						side={bar() ? 'bottom' : 'top'}
						align={bar() ? 'end' : 'start'}
						sideOffset={6}
					>
						<div class='pg-account-head'>
							<Avatar account={account()} class='pg-avatar pg-avatar-lg' />
							<div class='pg-account-text'>
								<span class='pg-account-name'>{account().name}</span>
								<span class='pg-account-status' data-state={cloud().status.kind}>
									{syncLabel(cloud().status)}
								</span>
								<Show when={trouble(cloud().status)}>
									{(reason) => <span class='pg-account-trouble'>{reason()}</span>}
								</Show>
							</div>
						</div>
						<MenuSeparator />
						<MenuItem
							disabled={cloud().status.kind === 'syncing'}
							onSelect={() => void cloud().sync()}
						>
							<RefreshIcon />
							Sync now
						</MenuItem>
						<MenuItem onSelect={() => void props.workspace.signOut()}>
							<SignOutIcon />
							Sign out
						</MenuItem>
						<MenuSeparator />
						<MenuItem
							data-danger=''
							onSelect={() => void props.workspace.deleteOnline()}
						>
							<TrashIcon />
							Delete online copy
						</MenuItem>
					</MenuContent>
				</Menu>
			)}
		</Show>
	);
}
