import './phone.css';
import './phone-overlays.css';

import { Match, Show, Switch, createSignal } from 'solid-js';

import { IconPreviewScreen } from '~/playground/studio/icon-preview-screen';
import { PhoneQuestions } from '~/playground/sim/phone-questions';
import { PhoenixInspector } from '~/playground/sim/phoenix-inspector';
import { PhoneScreen } from '~/playground/sim/phone-screen';
import { StatusBar } from '~/playground/sim/status-bar';
import type { Session } from '~/playground/session';
import type { Studio } from '~/playground/studio';
import { type BackEdge, type Point, backEdge, backProgress } from '~/playground/back-gesture';

export type PhoneProps = { session: Session; studio: Studio };

type Swipe = { edge: BackEdge; start: Point; progress: number };

/**
 * The simulated phone: Discord's screens with astral running in them, and the system's own parts around them.
 * @param props The running session and the studio whose theme, icons and fonts it draws with.
 * @returns The phone.
 */
export function Phone(props: PhoneProps) {
	const [swipe, setSwipe] = createSignal<Swipe>();
	const isAndroid = () => props.session.platform === 'android';

	function startSwipe(event: PointerEvent & { currentTarget: HTMLDivElement }): void {
		const bounds = event.currentTarget.getBoundingClientRect();
		const start = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
		const edge = isAndroid() && backEdge(start.x, bounds.width, props.session.platform);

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

	function endSwipe(): void {
		const finished = swipe();

		setSwipe(undefined);

		if (finished?.progress === 1) {
			void props.session.control.phone.happen({ kind: 'back' });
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
						android: isAndroid(),
						light: props.studio.appTheme === 'light',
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
				<Switch>
					<Match when={props.session.route === 'icons'}>
						<StatusBar platform={props.session.platform} />
						<div class='display'>
							<IconPreviewScreen pack={props.studio.iconPack} />
						</div>
					</Match>
					<Match when={props.session.route !== 'icons'}>
						<PhoenixInspector why={(node) => props.session.control.why(node)}>
							<PhoneScreen
								phone={props.session.control.phone}
								platform={props.session.platform}
							/>
						</PhoenixInspector>
						<Show when={props.session.control.phone.past}>
							<button
								class='past-notice'
								type='button'
								onClick={() => props.session.control.phone.recall(null)}
							>
								Past · back to now
							</button>
						</Show>
						<Show when={props.session.control.problem}>
							<p class='core-failure'>{props.session.control.problem}</p>
						</Show>
						<StatusBar platform={props.session.platform} />
					</Match>
				</Switch>
				<div class='island' />
				<div class='overlay-layer'>
					<PhoneQuestions control={props.session.control} />
				</div>
				<Show when={isAndroid() && swipe()}>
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
				<div class={isAndroid() ? 'gesture-bar' : 'home-indicator'} />
			</div>
		</div>
	);
}
