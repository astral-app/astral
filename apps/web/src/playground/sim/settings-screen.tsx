import { For, Match, Show, Switch } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { list, type Context, type Report } from './report';
import { SettingRow } from './setting-row';
import { NavBar } from './parts';
import { Icon } from './icon';

export type SettingsScreenProps = { report: Report; ctx: Context; route: string };

type GroupProps = { title?: string; children: JSX.Element };
type NavigationRowProps = { title: string; detail?: string; open?: () => void; mark?: JSX.Element };
type IconRowsProps = { entries: [string, string][] };

const ACCOUNT: [string, string][] = [
	['Account', 'ic_mana_user'],
	['Content & Social', 'ic_mana_chat_shield'],
	['Data & Privacy', 'ic_mana_shield'],
	['Family Center', 'ic_mana_friends'],
];

const APP: [string, string][] = [
	['Voice', 'ic_mana_microphone'],
	['Notifications', 'ic_mana_bell'],
	['Appearance', 'ic_mana_paintbrush_thin'],
	['Accessibility', 'ic_mana_accessibility'],
	['Language', 'ic_mana_language'],
];

function SettingsGroup(props: GroupProps) {
	return (
		<div class='settings-group'>
			<Show when={props.title}>
				<div class='settings-group-title'>{props.title}</div>
			</Show>
			<div class='settings-card'>{props.children}</div>
		</div>
	);
}

function NavigationRow(props: NavigationRowProps) {
	return (
		<div class='settings-row nav' role='presentation' onClick={() => props.open?.()}>
			{props.mark}
			<div class='settings-row-text'>
				<div class='settings-row-title'>{props.title}</div>
			</div>
			<span class='row-chevron'>{props.detail ? `${props.detail} ›` : '›'}</span>
		</div>
	);
}

function IconRows(props: IconRowsProps) {
	return (
		<For each={props.entries}>
			{([title, name]) => (
				<NavigationRow title={title} mark={<Icon name={name} size={20} />} />
			)}
		</For>
	);
}

/**
 * Discord's Settings, astral's page in it and the plugin's own settings page.
 * @param props The report, context and the settings route that picks the page.
 * @returns The screen.
 */
export function SettingsScreen(props: SettingsScreenProps) {
	const sections = () =>
		list(props.report.settings).filter((section) => list(section.rows).length > 0);

	return (
		<div class='screen settings'>
			<Switch
				fallback={
					<>
						<NavBar title='Settings' back={() => props.ctx.navigate('profile')} />
						<div class='list-scroll'>
							<SettingsGroup title='Account Settings'>
								<IconRows entries={ACCOUNT} />
							</SettingsGroup>
							<SettingsGroup title='astral'>
								<NavigationRow
									title='astral'
									open={() => props.ctx.navigate('settings/astral')}
									mark={<span class='astral-star'>✦</span>}
								/>
							</SettingsGroup>
							<SettingsGroup title='App Settings'>
								<IconRows entries={APP} />
							</SettingsGroup>
						</div>
					</>
				}
			>
				<Match when={props.route === 'settings/astral'}>
					<NavBar title='astral' back={() => props.ctx.navigate('settings')} />
					<div class='list-scroll'>
						<SettingsGroup title='Plugins'>
							<NavigationRow
								title='Playground'
								detail='main.lua'
								open={() => props.ctx.navigate('settings/plugin')}
								mark={<span class='plugin-mark'>P</span>}
							/>
						</SettingsGroup>
					</div>
				</Match>
				<Match when={props.route === 'settings/plugin'}>
					<NavBar title='Playground' back={() => props.ctx.navigate('settings/astral')} />
					<div class='list-scroll'>
						<Show when={sections().length === 0}>
							<div class='settings-empty'>This plugin has no settings.</div>
						</Show>
						<For each={sections()} keyed={false}>
							{(section) => (
								<SettingsGroup title={section().title}>
									<For each={list(section().rows)} keyed={(row) => row.key}>
										{(row) => <SettingRow row={row()} ctx={props.ctx} />}
									</For>
								</SettingsGroup>
							)}
						</For>
					</div>
				</Match>
			</Switch>
		</div>
	);
}
