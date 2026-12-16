import './discord-fonts.css';
import './real-screen.css';

import { For, Show, createEffect, createSignal, flush } from 'solid-js';

import {
	capturedScreen,
	screenRender,
	seedDiscord,
	type MirrorView,
	type PhoenixNode,
} from '~/playground/engine/preview';

import { BACK, destinationOf, takesPress, type Motion, type PressKind } from './navigation';
import { nodeOf } from './phoenix-inspector';
import { PhoenixScreen } from './phoenix-view';

export type RealScreenProps = {
	name: string;
	through: number;
	theme?: string;
	emoji?: string;
	navigate?: (route: string) => void;
	revision?: number;
	extend?: (tree: PhoenixNode) => PhoenixNode;
	open?: (id: string) => boolean;
	mirror?: MirrorView;
	send?: (content: string) => boolean;
	draft?: (drafting: boolean) => void;
};

type Axis = 'x' | 'y';
type Point = { x: number; y: number };
type Press = {
	x: number;
	y: number;
	timer: ReturnType<typeof setTimeout>;
	highlight: ReturnType<typeof setTimeout>;
	scroller: HTMLElement | null;
	axis: Axis | null;
	lastX: number;
	lastY: number;
	lastTime: number;
	velocity: number;
	dragging: boolean;
};
type Shown = { scene: string; tree: PhoenixNode };
type Waiting = { scene: string; layers: number; done: () => void };
type Request = {
	name: string;
	through: number;
	theme: string;
	emoji: string;
	revision: number;
	mirror?: MirrorView;
};

const DEVICE_WIDTH = 393;
const DEVICE_HEIGHT = 852;
const LONG_PRESS_MS = 450;
const MAX_TAP_TRAVEL = 8;
const PRESS_DELAY_MS = 70;
const DECELERATION = 0.995;
const MIN_FLING = 0.02;
const VELOCITY_SMOOTHING = 0.8;
const FLING_WINDOW_MS = 80;
const MAX_FLING = 4;
const PAINT_DEADLINE_MS = 1000;
const COMPOSER = 'composer';
const SEND_BUTTON = 'send';

function layers(node: PhoenixNode): PhoenixNode[] {
	const filled =
		node.children.length > 1 &&
		node.children.every(
			(child) => child.props.height === 'fill' && child.props.absolute !== true,
		);

	return node.kind === 'view' && filled ? node.children.flatMap(layers) : [node];
}

function sameRequest(left: Request, right: Request): boolean {
	return (
		left.name === right.name &&
		left.through === right.through &&
		left.theme === right.theme &&
		left.emoji === right.emoji &&
		JSON.stringify(left.mirror) === JSON.stringify(right.mirror)
	);
}

function sceneOf({ name, through, mirror }: Request): string {
	return `${name}:${through}:${mirror?.channel ?? ''}`;
}

/**
 * One of Discord's real screens, replayed from a capture through core with the running plugins applied.
 * Taps and long presses open what Discord's own control would; drags scroll and fling.
 * @param props The capture, the batch to show, the theme and emoji style, and what opens another screen.
 * @returns The screen.
 */
export function RealScreen(props: RealScreenProps) {
	const [shown, setShown] = createSignal<Shown | null>(null);
	const [width, setWidth] = createSignal(DEVICE_WIDTH);
	const [failure, setFailure] = createSignal<string | null>(null);
	const scale = () => width() / DEVICE_WIDTH;
	let device: HTMLDivElement | undefined;
	let press: Press | null = null;
	let pressed: Element | null = null;
	let fling = 0;
	let motion: Motion | null = null;
	let waiting: Waiting | null = null;
	let latestTransition: ViewTransition | undefined;

	function scrollable(start: Element | null, axis: Axis): HTMLElement | null {
		let element = start;

		while (element && element !== device) {
			if (element instanceof HTMLElement) {
				const style = getComputedStyle(element);
				const overflow = axis === 'y' ? style.overflowY : style.overflowX;
				const room =
					axis === 'y'
						? element.scrollHeight - element.clientHeight
						: element.scrollWidth - element.clientWidth;

				if (/auto|scroll/.test(overflow) && room > 1) {
					return element;
				}
			}

			element = element.parentElement;
		}

		return null;
	}

	function scrollerAt(x: number, y: number, axis: Axis): HTMLElement | null {
		for (const hit of document.elementsFromPoint(x, y)) {
			if (!device?.contains(hit) || hit === device) {
				continue;
			}

			const found = scrollable(hit, axis);

			if (found) {
				return found;
			}
		}

		return null;
	}

	function highlight(element: Element | null) {
		pressed?.classList.remove('real-pressed');
		pressed = element;
		pressed?.classList.add('real-pressed');
	}

	function release() {
		if (!press) {
			return;
		}

		clearTimeout(press.timer);
		clearTimeout(press.highlight);
		highlight(null);
	}

	function glide(scroller: HTMLElement, axis: Axis, velocity: number) {
		let speed = Math.max(-MAX_FLING, Math.min(MAX_FLING, velocity));
		let previous = performance.now();

		function step(now: number) {
			const elapsed = now - previous;

			previous = now;
			speed *= DECELERATION ** elapsed;

			if (Math.abs(speed) < MIN_FLING) {
				return;
			}

			if (axis === 'y') {
				scroller.scrollTop -= speed * elapsed;
			} else {
				scroller.scrollLeft -= speed * elapsed;
			}

			fling = requestAnimationFrame(step);
		}

		fling = requestAnimationFrame(step);
	}

	function hitsAt({ x, y }: Point): Element[] {
		const root = device;

		return root
			? document.elementsFromPoint(x, y).filter((hit) => hit !== root && root.contains(hit))
			: [];
	}

	function isScrim(element: Element): boolean {
		return element instanceof HTMLElement && element.dataset.scrim !== undefined;
	}

	function targetAt(point: Point, kind: PressKind): Element | undefined {
		return hitsAt(point).find((hit) => {
			const node = nodeOf(hit);

			return isScrim(hit) || Boolean(node && takesPress(node, kind));
		});
	}

	function pressable(point: Point): Element | null {
		const target = targetAt(point, 'tap') ?? targetAt(point, 'long');

		return target && !isScrim(target) && !(target instanceof HTMLInputElement) ? target : null;
	}

	function leave(route: string, through: Motion | null) {
		motion = through;
		props.navigate?.(route);
	}

	function isComposer(element: EventTarget | null): element is HTMLInputElement {
		return (
			element instanceof HTMLInputElement &&
			nodeOf(element)?.props.accessibilityId === COMPOSER
		);
	}

	function sendDraft() {
		const composer = [...(device?.querySelectorAll('input') ?? [])].find(isComposer);

		if (composer && props.send?.(composer.value)) {
			for (const scroller of device?.querySelectorAll('.phoenix-gpu-scroller') ?? []) {
				scroller.scrollTop = scroller.scrollHeight;
			}

			composer.value = '';
			composer.focus();
		}
	}

	function keyDown(event: KeyboardEvent) {
		if (event.key === 'Enter' && !event.isComposing && isComposer(event.target)) {
			event.preventDefault();
			sendDraft();
		}
	}

	function typed(event: InputEvent) {
		if (isComposer(event.target)) {
			props.draft?.(event.target.value.trim() !== '');
		}
	}

	function follow(kind: PressKind, point: Point) {
		const target = targetAt(point, kind);
		const node = target && nodeOf(target);
		const id = node?.props.accessibilityId;

		if (!target) {
			return;
		}

		if (isScrim(target)) {
			leave(BACK, 'sheet');
			return;
		}

		if (target instanceof HTMLInputElement) {
			target.focus();
			return;
		}

		if (kind === 'tap' && typeof id === 'string' && props.open?.(id)) {
			return;
		}

		if (kind === 'tap' && id === SEND_BUTTON) {
			sendDraft();
			return;
		}

		const destination = node && destinationOf(node, kind);

		if (destination) {
			leave(destination.route, destination.motion);
		}
	}

	function pointerDown(event: PointerEvent) {
		cancelAnimationFrame(fling);

		const point = { x: event.clientX, y: event.clientY };
		const timer = setTimeout(() => {
			release();
			press = null;
			follow('long', point);
		}, LONG_PRESS_MS);
		const highlightTimer = setTimeout(
			() => press && highlight(pressable(point)),
			PRESS_DELAY_MS,
		);

		press = {
			x: event.clientX,
			y: event.clientY,
			timer,
			highlight: highlightTimer,
			scroller: null,
			axis: null,
			lastX: event.clientX,
			lastY: event.clientY,
			lastTime: event.timeStamp,
			velocity: 0,
			dragging: false,
		};

		if (event.isTrusted) {
			device?.setPointerCapture(event.pointerId);
		}
	}

	function startDrag(current: Press, event: PointerEvent): boolean {
		const dx = event.clientX - current.x;
		const dy = event.clientY - current.y;

		if (Math.hypot(dx, dy) <= MAX_TAP_TRAVEL) {
			return false;
		}

		release();
		current.dragging = true;
		current.axis = Math.abs(dy) >= Math.abs(dx) ? 'y' : 'x';
		current.scroller = scrollerAt(current.x, current.y, current.axis);

		return true;
	}

	function pointerMove(event: PointerEvent) {
		if (!press || (!press.dragging && !startDrag(press, event))) {
			return;
		}

		const axis = press.axis ?? 'y';
		const delta =
			(axis === 'y' ? event.clientY - press.lastY : event.clientX - press.lastX) / scale();
		const elapsed = Math.max(1, event.timeStamp - press.lastTime);

		press.velocity =
			press.velocity * (1 - VELOCITY_SMOOTHING) + (delta / elapsed) * VELOCITY_SMOOTHING;

		if (press.scroller && axis === 'y') {
			press.scroller.scrollTop -= delta;
		} else if (press.scroller) {
			press.scroller.scrollLeft -= delta;
		}

		press.lastX = event.clientX;
		press.lastY = event.clientY;
		press.lastTime = event.timeStamp;
	}

	function pointerUp(event: PointerEvent) {
		if (!press) {
			return;
		}

		release();

		const ended = press;

		press = null;

		if (!ended.dragging) {
			follow('tap', { x: ended.x, y: ended.y });

			return;
		}

		if (ended.scroller && ended.axis && event.timeStamp - ended.lastTime < FLING_WINDOW_MS) {
			glide(ended.scroller, ended.axis, ended.velocity);
		}
	}

	function pointerCancel() {
		release();
		press = null;
	}

	function painted(scene: string | undefined) {
		if (waiting && waiting.scene === scene) {
			waiting.layers -= 1;

			if (waiting.layers <= 0) {
				waiting.done();
			}
		}
	}

	function swap(next: Shown | null): Promise<void> {
		return new Promise((done) => {
			const timer = setTimeout(done, PAINT_DEADLINE_MS);

			waiting = next && {
				scene: next.scene,
				layers: layers(next.tree).length,
				done: () => {
					clearTimeout(timer);
					waiting = null;
					done();
				},
			};
			setShown(next);
			flush();

			if (!next) {
				done();
			}
		});
	}

	function show(next: Shown | null) {
		const kind = motion;
		const moves = kind && !matchMedia('(prefers-reduced-motion: reduce)').matches;

		motion = null;

		if (!device || shown()?.scene === next?.scene || !('startViewTransition' in document)) {
			setShown(next);
			flush();

			return;
		}

		const transition = document.startViewTransition(() => swap(next));
		const name = moves ? kind : 'none';

		document.documentElement.dataset.realMotion = name;
		void transition.finished.finally(() => {
			if (latestTransition === transition) {
				delete document.documentElement.dataset.realMotion;
			}
		});
		latestTransition = transition;
	}

	async function render(request: Request) {
		await capturedScreen(request.name);

		if (request.revision > 0) {
			await seedDiscord(
				request.name,
				request.mirror && { through: request.through, mirror: request.mirror },
			);
		}

		return screenRender(request.name, request);
	}

	function current(): Request {
		return {
			name: props.name,
			through: props.through,
			theme: props.theme ?? '',
			emoji: props.emoji ?? '',
			revision: props.revision ?? 0,
			mirror: props.mirror,
		};
	}

	createEffect(current, (request) => {
		setFailure(null);
		render(request)
			.then((result) => {
				if (sameRequest(request, current())) {
					show(
						result.tree && {
							scene: sceneOf(request),
							tree: props.extend?.(result.tree) ?? result.tree,
						},
					);
				}
			})
			.catch((error: Error) => setFailure(error.message));
	});

	function measure(element: HTMLDivElement) {
		const observer = new ResizeObserver(() => setWidth(element.clientWidth || DEVICE_WIDTH));

		observer.observe(element);
	}

	return (
		<div class='real-screen' ref={measure}>
			<Show when={!failure()} fallback={<p class='real-screen-failure'>{failure()}</p>}>
				<Show when={shown()}>
					{(screen) => (
						<div
							class='real-screen-device'
							ref={(element) => (device = element)}
							style={{
								width: `${DEVICE_WIDTH}px`,
								height: `${DEVICE_HEIGHT}px`,
								scale: String(scale()),
							}}
							onPointerDown={pointerDown}
							onPointerMove={pointerMove}
							onPointerUp={pointerUp}
							onPointerCancel={pointerCancel}
							onKeyDown={keyDown}
							onInput={typed}
							onContextMenu={(event) => event.preventDefault()}
							role='presentation'
						>
							<For each={layers(screen().tree)} keyed={false}>
								{(layer) => (
									<PhoenixScreen
										node={layer()}
										scene={screen().scene}
										painted={painted}
									/>
								)}
							</For>
						</div>
					)}
				</Show>
			</Show>
		</div>
	);
}
