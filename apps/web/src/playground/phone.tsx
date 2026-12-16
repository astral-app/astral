import './phone.css';
import './phone-overlays.css';

import { For, Match, Show, Switch, createEffect, createSignal, onCleanup } from 'solid-js';

import { ASTRAL_ROW_ID, withAstralSection } from '~/playground/sim/settings-section';
import { PhoenixSheet, PhoenixToast } from '~/playground/sim/phoenix-overlays';
import { OPENED_CAPTURE, openedCut } from '~/playground/sim/opened-capture';
import { IconPreviewScreen } from '~/playground/studio/icon-preview-screen';
import { MembersScreen, ProfileScreen } from '~/playground/sim/people';
import { BACK, routeBehind } from '~/playground/sim/navigation';
import { REAL_CUTS, type RealCut } from '~/playground/sim/screen-cuts';
import { PhoenixInspector } from '~/playground/sim/phoenix-inspector';
import { SettingsScreen } from '~/playground/sim/settings-screen';
import {
	draft,
	followServer,
	mirrorView,
	pickChannel,
	sendHere,
} from '~/playground/sim/server-mirror';
import { MessageMenu } from '~/playground/sim/message-menu';
import { ChatScreen } from '~/playground/sim/chat-screen';
import { RealScreen } from '~/playground/sim/real-screen';
import { withOpenVoicePanel } from '~/playground/sim/voice-panel';
import type { PhoenixNode } from '~/playground/engine/preview';
import type { Session } from '~/playground/session';
import { Alert } from '~/playground/sim/overlays';
import type { Studio } from '~/playground/studio';
import { list } from '~/playground/sim/report';
import { type BackEdge, type Point, backEdge, backProgress } from '~/playground/back-gesture';

const EXTENSIONS: Record<string, (tree: PhoenixNode) => PhoenixNode> = {
	settings: withAstralSection,
	voice: withOpenVoicePanel,
};

export type PhoneProps = { session: Session; studio: Studio };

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

	onCleanup(followServer());

	function realScreen(): RealCut | undefined {
		const route = props.session.route;

		if (route === 'capture') {
			return openedCut() ? { name: OPENED_CAPTURE, cut: openedCut() } : undefined;
		}

		return REAL_CUTS[route];
	}

	function leaveScreen() {
		const behind = routeBehind(props.session.route, props.session);

		if (behind) {
			props.session.navigate(behind);
		} else {
			props.session.back();
		}
	}

	function openScreen(route: string) {
		if (route === BACK) {
			leaveScreen();
		} else {
			props.session.navigate(route);
		}
	}

	function openRow(id: string): boolean {
		if (id !== ASTRAL_ROW_ID) {
			return pickChannel(id);
		}

		props.session.navigate('settings/astral');

		return true;
	}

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
	const [swipe, setSwipe] = createSignal<{ edge: BackEdge; start: Point; progress: number }>();

	function goBack(screen: HTMLElement): void {
		const alert = openAlert();
		const sheet = openSheet();

		if (alert) {
			props.session.push({ kind: 'alert', alert: alert.id, confirmed: false });
		} else if (sheet) {
			props.session.push({ kind: 'sheet_closed', sheet: sheet.id });
		} else {
			const buttons = [...screen.querySelectorAll<HTMLButtonElement>('.nav-back')];
			const button = buttons.findLast((candidate) => candidate.textContent?.trim());

			if (button) {
				button.click();
			} else if (realScreen()) {
				leaveScreen();
			} else {
				props.session.back();
			}
		}
	}

	function startSwipe(event: PointerEvent & { currentTarget: HTMLDivElement }): void {
		const bounds = event.currentTarget.getBoundingClientRect();
		const start = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
		const edge = backEdge(start.x, bounds.width, props.session.platform);

		if (edge) {
			setSwipe({ edge, start, progress: 0 });
		}
	}

	function moveSwipe(event: PointerEvent & { currentTarget: HTMLDivElement }): void {
		const current = swipe();

		if (current) {
			const bounds = event.currentTarget.getBoundingClientRect();
			const point = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
			setSwipe({ ...current, progress: backProgress(current.edge, current.start, point) });
		}
	}

	function endSwipe(event: PointerEvent & { currentTarget: HTMLDivElement }): void {
		const finished = swipe();
		setSwipe(undefined);

		if (finished?.progress === 1) {
			goBack(event.currentTarget);
		}
	}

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
						android: props.session.platform === 'android',
						themed: Object.keys(props.studio.phoneStyle).length > 0,
						'font-packed': Boolean(props.studio.fontRules),
					},
				]}
				style={style()}
				onPointerDown={startSwipe}
				onPointerMove={moveSwipe}
				onPointerUp={endSwipe}
				onPointerCancel={() => setSwipe(undefined)}
				onPointerLeave={() => setSwipe(undefined)}
			>
				<Show when={props.studio.fontRules}>
					<style id='font-pack-preview'>{props.studio.fontRules}</style>
				</Show>
				<Show when={props.session.route !== 'icons' && realScreen()}>
					{(real) => (
						<>
							<PhoenixInspector>
								<RealScreen
									name={real().name}
									through={real().cut}
									theme={props.studio.themeSource}
									emoji={props.studio.emojiImages}
									navigate={openScreen}
									revision={props.session.coreRevision}
									extend={EXTENSIONS[real().name]}
									open={openRow}
									mirror={mirrorView(real().name)}
									send={sendHere}
									draft={draft}
								/>
							</PhoenixInspector>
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
							<PhoenixToast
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
							<PhoenixSheet
								entry={sheet()}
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
				<Show when={props.session.platform === 'android' && swipe()}>
					{(current) => (
						<div
							class={[
								'back-gesture',
								current().edge,
								{ ready: current().progress === 1 },
							]}
							style={{
								top: `${current().start.y}px`,
								'--back-progress': String(current().progress),
							}}
						>
							‹
						</div>
					)}
				</Show>
				<div
					class={props.session.platform === 'android' ? 'gesture-bar' : 'home-indicator'}
				/>
			</div>
		</div>
	);
}
