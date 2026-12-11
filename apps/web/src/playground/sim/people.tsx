import { For, Show } from 'solid-js';

import {
	decorations,
	list,
	nameOf,
	relabel,
	type Context,
	type Report,
	type World,
} from './report';
import { Avatar, Decorated, NavBar } from './parts';
import { Inserts } from './inserts';

export type ScreenProps = { report: Report; world: World; ctx: Context };

const PROFILE_BANNER = 'linear-gradient(135deg, hsl(235 80% 66%), hsl(290 70% 60%))';

/**
 * The member list: everyone in the world, with their decorations and an APP tag on bots.
 * @param props The report, world and context.
 * @returns The screen.
 */
export function MembersScreen(props: ScreenProps) {
	const users = () => Object.values(props.world.users ?? {});

	return (
		<div class='screen members'>
			<NavBar title='Members' back={() => props.ctx.navigate('chat')} />
			<div class='list-scroll'>
				<div class='list-heading'>Online — {users().length}</div>
				<For each={users()} keyed={(user) => user.id}>
					{(user) => (
						<div class='member-row'>
							<Avatar user={user()} size={36}>
								<span class='presence' />
							</Avatar>
							<div>
								<div class='member-line'>
									<Decorated
										specs={decorations(
											props.report,
											`member.name:${user().id}`,
										)}
									>
										<span class='member-name'>
											{relabel(
												props.report,
												`member.name:${user().id}`,
												nameOf(user()),
											)}
										</span>
									</Decorated>
									<Show when={user().bot}>
										<span class='app-tag'>APP</span>
									</Show>
								</div>
								<div class='member-status'>
									{user().bot ? 'Playing with plugins' : 'Online'}
								</div>
							</div>
						</div>
					)}
				</For>
			</div>
		</div>
	);
}

/**
 * The signed-in user's profile, with the tabs plugins add and a way into Settings and back to the chat.
 * @param props The report, world and context.
 * @returns The screen.
 */
export function ProfileScreen(props: ScreenProps) {
	const me = () => props.world.users?.[props.world.me];
	const tabs = () => list(props.report.profile_tabs);
	const names = () => ['Activity', 'Wishlist', ...tabs().map((tab) => tab.label)];
	const selected = () => tabs().find((tab) => tab.label === props.ctx.profileTab);
	const nameKey = () => `profile.name:${props.world.me}`;

	return (
		<div class='screen profile'>
			<div class='profile-banner' style={{ background: PROFILE_BANNER }}>
				<button
					class='profile-gear'
					type='button'
					aria-label='Settings'
					onClick={() => props.ctx.navigate('settings')}
				>
					⚙
				</button>
			</div>
			<Avatar user={me()} size={88} extra='profile-avatar'>
				<span class='presence large' />
			</Avatar>
			<div class='profile-card'>
				<div class='profile-name-line'>
					<Decorated specs={decorations(props.report, nameKey())}>
						<span class='profile-name'>
							{relabel(props.report, nameKey(), nameOf(me()))}
						</span>
					</Decorated>
				</div>
				<div class='profile-username'>{me()?.username ?? ''}</div>
				<div class='profile-badges'>
					<span class='badge nitro'>◆</span>
					<span class='badge astral'>✦</span>
				</div>
				<button class='profile-edit' type='button'>
					Edit Profile
				</button>
			</div>
			<div class='profile-tabs'>
				<For each={names()} keyed={(name) => name}>
					{(name) => (
						<span
							class={{ active: name() === props.ctx.profileTab }}
							role='presentation'
							onClick={() => props.ctx.selectProfileTab(name())}
						>
							{name()}
						</span>
					)}
				</For>
			</div>
			<div class='profile-pane'>
				<Show
					when={selected()}
					fallback={<div class='profile-empty'>No recent activity</div>}
				>
					{(tab) => (
						<Inserts
							specs={tab().nodes}
							press={(action, value) =>
								props.ctx.push({
									kind: 'insert',
									index: tab().index,
									action,
									value,
								})
							}
						/>
					)}
				</Show>
			</div>
			<button
				class='profile-open-chat'
				type='button'
				onClick={() => props.ctx.navigate('chat')}
			>
				Open #general
			</button>
		</div>
	);
}
