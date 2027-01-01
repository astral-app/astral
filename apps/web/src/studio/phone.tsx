import './phone.css';
import './phone-overlays.css';

import { Match, Show, Switch, createEffect, createSignal } from 'solid-js';

import { IconPreviewScreen } from '~/studio/builders/icon-preview-screen';
import { HomeScreen, LockScreen, NotificationBanner, SystemEdges } from '~/studio/sim/lock-screen';
import { PhoneQuestions } from '~/studio/sim/phone-questions';
import { ArrangeOverlay } from '~/studio/sim/arrange-overlay';
import { PerfOverlay } from '~/studio/sim/perf-overlay';
import { edit } from '~/studio/builders/editable';
import { MAX_RULES } from '~/studio/builders/element-rules';
import { tokenNamed } from '~/studio/colors';
import { pickedColours } from '~/studio/sim/colour-pick';
import { pickedElements, type PickedElement } from '~/studio/elements/element-picks';
import { setPickingColours } from '~/studio/sim/inspecting';
import { setPackFamily } from '~/studio/sim/label-runs';
import { PREVIEW_FAMILY } from '~/studio/builders/font-pack';
import { PhoenixInspector } from '~/studio/sim/phoenix-inspector';
import { PhoneScreen } from '~/studio/sim/phone-screen';
import { StatusBar } from '~/studio/sim/status-bar';
import { displaySize } from '~/studio/phone-size';
import type { ScreenNode } from '~/studio/engine/phone';
import type { Session } from '~/studio/session';
import type { Studio } from '~/studio/studio';
import { type BackEdge, type Point, backEdge, backProgress } from '~/studio/back-gesture';
import { directionFor } from './sim/direction';
import { COLOUR_VISION_FILTER, colourVision } from './sim/colour-vision';
import { ColourVisionFilter } from './sim/colour-vision-filter';

export type PhoneProps = { session: Session; studio: Studio };

function showColourRow(from: string) {
	requestAnimationFrame(() => {
		const row = document.querySelector(`.builder-color-row[data-from="${from}"]`);

		row?.scrollIntoView({ block: 'center', behavior: 'smooth' });
		row?.classList.remove('picked');
		void row?.getBoundingClientRect();
		row?.classList.add('picked');
	});
}

function mapToken(studio: Studio, token: string) {
	const from = tokenNamed(studio.palette, token)?.toUpperCase();

	if (!from) {
		return;
	}

	if (!studio.theme.colors.some((entry) => entry.from.toUpperCase() === from)) {
		edit(studio.theme, (theme) => theme.colors.push({ from, to: from }));
	}

	showColourRow(from);
}

function restyle(studio: Studio, { id, exact }: PickedElement) {
	const known = studio.theme.elements.some((rule) => rule.id === id);

	if (!known && studio.theme.elements.length < MAX_RULES) {
		edit(studio.theme, (theme) => theme.elements.push(exact ? { id, exact } : { id }));
	}

	requestAnimationFrame(() => {
		document
			.querySelector(`.element-rule[data-element="${CSS.escape(id)}"]`)
			?.scrollIntoView({ block: 'center', behavior: 'smooth' });
	});
}

type Swipe = { edge: BackEdge; start: Point; progress: number };

const BEZEL = 9;
const FRAME = 13;

function grown(radii: string, by: number): string {
	return radii
		.split(' ')
		.map((radius) => `${Number.parseFloat(radius) + by}px`)
		.join(' ');
}

/**
 * The simulated phone: Discord's screens with astral running in them, and the system's own parts around them.
 * @param props The running session and the studio whose theme, icons and fonts it draws with.
 * @returns The phone.
 */
export function Phone(props: PhoneProps) {
	const [swipe, setSwipe] = createSignal<Swipe>();
	const isAndroid = () => props.session.platform === 'android';

	createEffect(
		() => (props.studio.fontRules ? PREVIEW_FAMILY : undefined),
		(family) => {
			setPackFamily(family);
		},
	);

	createEffect(
		() => props.studio.mode === 'theme',
		(themed) => {
			setPickingColours(themed);
		},
	);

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
		filter: colourVision() ? `url(#${COLOUR_VISION_FILTER})` : undefined,
	});

	const shaped = () => props.session.shape !== 'portrait';

	const frame = () => {
		const display = displaySize(props.session.platform, props.session.shape);

		return shaped()
			? {
					'--display-width': `${display.width}px`,
					'--display-height': `${display.height}px`,
					'--display-radius': display.radius,
					'--bezel-radius': grown(display.radius, BEZEL),
					'--frame-radius': grown(display.radius, FRAME),
				}
			: {};
	};

	return (
		<div
			class='pg-handset'
			data-platform={props.session.platform}
			data-shape={shaped() ? props.session.shape : undefined}
			style={frame()}
		>
			<ColourVisionFilter />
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
						<PhoenixInspector
							why={(node) => props.session.control.why(node)}
							trail={{
								plugin: props.session.control.addonId,
								cameFrom: (question) => props.session.control.cameFrom(question),
								open: (place) => (props.session.place = place),
							}}
							colours={
								props.studio.mode === 'theme'
									? (node) =>
											pickedColours(
												node,
												props.studio.palette,
												props.studio.theme,
											)
									: undefined
							}
							onToken={(token) => mapToken(props.studio, token)}
							elements={(node) => {
								const tree = props.session.control.phone.frame?.tree;

								return tree ? pickedElements(tree, (node as ScreenNode).id) : [];
							}}
							onElement={(element) => restyle(props.studio, element)}
						>
							<ArrangeOverlay session={props.session}>
								<PhoneScreen
									phone={props.session.control.phone}
									platform={props.session.platform}
									shape={props.session.shape}
									direction={directionFor(props.session.locale)}
								/>
							</ArrangeOverlay>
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
				<Show
					when={props.session.shape === 'duo-half' || props.session.shape === 'duo-open'}
				>
					<div class='fold' data-half={props.session.shape === 'duo-half'} />
				</Show>
				<div class='overlay-layer'>
					<PhoneQuestions control={props.session.control} />
					<NotificationBanner control={props.session.control} />
					<HomeScreen control={props.session.control} />
					<LockScreen control={props.session.control} />
					<SystemEdges control={props.session.control} />
					<PerfOverlay control={props.session.control} />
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
