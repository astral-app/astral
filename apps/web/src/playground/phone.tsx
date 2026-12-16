import './phone.css';
import './phone-overlays.css';

import { For, Match, Show, Switch, createEffect, createSignal, onCleanup } from 'solid-js';

import {
	ASTRAL_ROW_ID,
	PLUGINS_ROW_ID,
	withAstralSection,
} from '~/playground/sim/settings-section';
import { PhoenixSheet, PhoenixToast } from '~/playground/sim/phoenix-overlays';
import { OPENED_CAPTURE, openedCut } from '~/playground/sim/opened-capture';
import { IconPreviewScreen } from '~/playground/studio/icon-preview-screen';
import { MembersScreen, ProfileScreen } from '~/playground/sim/people';
import { BACK, routeBehind, routeUnder } from '~/playground/sim/navigation';
import { REAL_CUTS, type RealCut } from '~/playground/sim/screen-cuts';
import { PhoenixInspector } from '~/playground/sim/phoenix-inspector';
import { SettingsScreen } from '~/playground/sim/settings-screen';
import {
	draft,
	followServer,
	canWrite,
	mirrorView,
	actOnMessage,
	holdMessage,
	pickChannel,
	replyTo,
	sendHere,
} from '~/playground/sim/server-mirror';
import { MessageMenu } from '~/playground/sim/message-menu';
import { ChatScreen } from '~/playground/sim/chat-screen';
import { StatusBar } from '~/playground/sim/status-bar';
import { RealScreen } from '~/playground/sim/real-screen';
import { withOpenEmojiPicker, withOpenVoicePanel } from '~/playground/sim/resting';
import type { PhoenixNode } from '~/playground/engine/preview';
import type { Session } from '~/playground/session';
import { Alert } from '~/playground/sim/overlays';
import type { Studio } from '~/playground/studio';
import { list } from '~/playground/sim/report';
import { type BackEdge, type Point, backEdge, backProgress } from '~/playground/back-gesture';

const EXTENSIONS: Record<string, (tree: PhoenixNode) => PhoenixNode> = {
	settings: withAstralSection,
	voice: withOpenVoicePanel,
	emoji: withOpenEmojiPicker,
};

const AUTHOR_ID = /^message\.(?:avatar|author):(\d+)$/;
const CANCEL_REPLY_ID = 'composer.context.cancel';

export type PhoneProps = { session: Session; studio: Studio };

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

	function screenUnder(): RealCut | undefined {
		const route = routeUnder(props.session.route, props.session);

		return route === undefined ? undefined : REAL_CUTS[route];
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
		if (id === CANCEL_REPLY_ID) {
			replyTo(null);

			return true;
		}

		const author = AUTHOR_ID.exec(id)?.[1];

		if (author) {
			holdMessage(author);
		}

		actOnMessage(id);

		if (id !== ASTRAL_ROW_ID && id !== PLUGINS_ROW_ID) {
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

		const dragged = props.session.platform === 'ios' && realScreen();

		if (edge && (!dragged || openSheet() || openAlert())) {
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
									extend={(name, tree) => EXTENSIONS[name]?.(tree) ?? tree}
									under={screenUnder()}
									open={openRow}
									mirror={mirrorView(real().name)}
									send={sendHere}
									replies={canWrite()}
									reply={replyTo}
									hold={holdMessage}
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
