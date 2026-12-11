import './phone.css';
import './phone-overlays.css';

import { For, Match, Show, Switch, createEffect, createSignal } from 'solid-js';

import { ASTRAL_ROW_ID, withAstralSection } from '~/playground/sim/settings-section';
import { IconPreviewScreen } from '~/playground/studio/icon-preview-screen';
import { MembersScreen, ProfileScreen } from '~/playground/sim/people';
import { SettingsScreen } from '~/playground/sim/settings-screen';
import { MessageMenu } from '~/playground/sim/message-menu';
import { ChatScreen } from '~/playground/sim/chat-screen';
import { RealScreen } from '~/playground/sim/real-screen';
import { Alert, Toast } from '~/playground/sim/overlays';
import type { Session } from '~/playground/session';
import type { Studio } from '~/playground/studio';
import { list } from '~/playground/sim/report';
import { Sheet } from '~/playground/sim/sheet';

export type PhoneProps = { session: Session; studio: Studio };

type RealCut = { name: string; cut: number };

const FLOW_CUTS: Record<string, number> = { chat: 10, home: 14 };
const SESSION_CUTS: Record<string, number> = { profile: 36, members: 43 };
const SETTINGS_CUT = 20;
const VOICE_CUT = 19;
const TOUR_CUTS: Record<string, number> = {
	menu: 10,
	emoji: 17,
	search: 29,
	servers: 33,
	dms: 38,
	notifications: 41,
	you: 49,
};

function StatusBar() {
	return (
		<div class='status-bar'>
			<span class='status-time'>9:41</span>
			<span class='status-icons'>
				<svg class='status-signal' viewBox='0 0 18 12' aria-hidden='true'>
					<rect x='0' y='8' width='3' height='4' rx='1' />
					<rect x='5' y='5.5' width='3' height='6.5' rx='1' />
					<rect x='10' y='3' width='3' height='9' rx='1' />
					<rect x='15' y='0' width='3' height='12' rx='1' />
				</svg>
				<svg class='status-wifi' viewBox='0 0 16 12' aria-hidden='true'>
					<path d='M8 2.3c2.3 0 4.4.9 6 2.4l1.2-1.2A10.2 10.2 0 0 0 8 .6 10.2 10.2 0 0 0 .8 3.5L2 4.7a8.5 8.5 0 0 1 6-2.4Z' />
					<path d='M8 5.6c1.4 0 2.6.5 3.6 1.4l1.2-1.2A6.8 6.8 0 0 0 8 3.9a6.8 6.8 0 0 0-4.8 1.9L4.4 7A5.1 5.1 0 0 1 8 5.6Z' />
					<path d='M8 8.9c.5 0 .9.2 1.2.5L8 11.8 6.8 9.4c.3-.3.7-.5 1.2-.5Z' />
				</svg>
				<span class='status-battery'>
					<span class='status-battery-level' />
				</span>
			</span>
		</div>
	);
}

/**
 * The simulated Discord phone: the screen the session's route picks, toasts, and the menu, sheet and alert the plugin opened.
 * Inside the display it keeps Discord's colours, recoloured by the studio's theme and fonts.
 * @param props The running session and the studio whose theme, icons and fonts it draws with.
 * @returns The phone.
 */
export function Phone(props: PhoneProps) {
	const report = () => props.session.report;
	const world = () => report()?.world;
	const [flowCut, setFlowCut] = createSignal<number | null>(null);

	function realScreen(): RealCut | undefined {
		const route = props.session.route;

		if (route === 'home' || route === 'chat') {
			return { name: 'flow', cut: flowCut() ?? FLOW_CUTS[route] };
		}

		if (route === 'settings') {
			return { name: 'settings', cut: SETTINGS_CUT };
		}

		if (route === 'voice') {
			return { name: 'voice', cut: VOICE_CUT };
		}

		if (route in TOUR_CUTS) {
			return { name: 'tour', cut: TOUR_CUTS[route] };
		}

		return route in SESSION_CUTS ? { name: 'session', cut: SESSION_CUTS[route] } : undefined;
	}

	function openAstralRow(id: string): boolean {
		if (id !== ASTRAL_ROW_ID) {
			return false;
		}

		props.session.navigate('settings/astral');

		return true;
	}

	createEffect(
		() => props.session.route,
		() => {
			setFlowCut(null);
		},
	);

	createEffect(
		() => [props.session.source, Boolean(realScreen())] as const,
		([, real]) => {
			if (real) {
				props.session.syncCore();
			}
		},
	);

	function shown() {
		const current = report();

		return current?.world ? { report: current, world: current.world } : undefined;
	}

	function menu() {
		const current = shown();
		const id = props.session.menu;

		return current && id ? { ...current, id } : undefined;
	}

	const openSheet = () =>
		list(report()?.sheets).find((entry) => entry.id === props.session.sheet);
	const openAlert = () =>
		list(report()?.alerts).find((entry) => entry.id === props.session.alert);
	const style = () => ({
		...props.studio.phoneStyle,
		'--pack-font': props.studio.fontRules ? '"astral-font-pack"' : undefined,
	});

	return (
		<div class='pg-handset'>
			<div
				class={[
					'pg-phone',
					{
						themed: Object.keys(props.studio.phoneStyle).length > 0,
						'font-packed': Boolean(props.studio.fontRules),
					},
				]}
				style={style()}
			>
				<Show when={props.studio.fontRules}>
					<style id='font-pack-preview'>{props.studio.fontRules}</style>
				</Show>
				<Show when={props.session.route !== 'icons' && realScreen()}>
					{(real) => (
						<>
							<RealScreen
								name={real().name}
								through={real().cut}
								theme={props.studio.themeSource}
								emoji={props.studio.emojiImages}
								navigate={setFlowCut}
								revision={props.session.coreRevision}
								extend={real().name === 'settings' ? withAstralSection : undefined}
								open={openAstralRow}
							/>
							<Show when={props.session.coreFailure}>
								<p class='core-failure'>{props.session.coreFailure}</p>
							</Show>
						</>
					)}
				</Show>
				<StatusBar />
				<div class='island' />
				<div class='display'>
					<Switch>
						<Match when={props.session.route === 'icons'}>
							<IconPreviewScreen pack={props.studio.iconPack} />
						</Match>
						<Match when={!realScreen() && shown()}>
							{(screen) => (
								<Switch
									fallback={
										<ChatScreen
											report={screen().report}
											world={screen().world}
											ctx={props.session.context}
										/>
									}
								>
									<Match when={props.session.route === 'members'}>
										<MembersScreen
											report={screen().report}
											world={screen().world}
											ctx={props.session.context}
										/>
									</Match>
									<Match when={props.session.route === 'profile'}>
										<ProfileScreen
											report={screen().report}
											world={screen().world}
											ctx={props.session.context}
										/>
									</Match>
									<Match when={props.session.route.startsWith('settings')}>
										<SettingsScreen
											report={screen().report}
											ctx={props.session.context}
											route={props.session.route}
										/>
									</Match>
								</Switch>
							)}
						</Match>
					</Switch>
				</div>
				<div class='toast-layer' aria-live='polite'>
					<For each={props.session.toasts} keyed={(shown) => shown.key}>
						{(shown) => (
							<Toast
								entry={shown().entry}
								leaving={shown().leaving}
								press={(button) => props.session.pressToast(shown(), button)}
								close={() => props.session.closeToast(shown(), true)}
							/>
						)}
					</For>
				</div>
				<div class='overlay-layer'>
					<Show when={menu()}>
						{(open) => (
							<MessageMenu
								report={open().report}
								world={open().world}
								messageId={open().id}
								ctx={props.session.context}
							/>
						)}
					</Show>
					<Show when={openSheet()}>
						{(sheet) => (
							<Sheet
								entry={sheet()}
								world={world()}
								act={(action, value) =>
									props.session.push({
										kind: 'sheet',
										sheet: sheet().id,
										action,
										value,
									})
								}
								dismiss={() =>
									props.session.push({ kind: 'sheet_closed', sheet: sheet().id })
								}
							/>
						)}
					</Show>
					<Show when={openAlert()}>
						{(alert) => (
							<Alert
								entry={alert()}
								answer={(confirmed) =>
									props.session.push({
										kind: 'alert',
										alert: alert().id,
										confirmed,
									})
								}
							/>
						)}
					</Show>
				</div>
				<div class='home-indicator' />
			</div>
		</div>
	);
}
