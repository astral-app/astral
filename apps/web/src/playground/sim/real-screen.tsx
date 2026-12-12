import './discord-fonts.css';
import './real-screen.css';

import { For, Show, createEffect, createSignal, flush } from 'solid-js';

import {
	capturedScreen,
	screenRender,
	seedDiscord,
	type CapturedScreen,
	type PhoenixNode,
	type Transition,
} from '~/playground/engine/preview';

import { PhoenixScreen } from './phoenix-view';

export type RealScreenProps = {
	name: string;
	through: number;
	theme?: string;
	emoji?: string;
	navigate?: (cut: number) => void;
	revision?: number;
	extend?: (tree: PhoenixNode) => PhoenixNode;
	open?: (id: string) => boolean;
};

type Motion = 'push' | 'pop' | 'sheet';
type Axis = 'x' | 'y';
type Point = { x: number; y: number };
type Press = {
	x: number;
	y: number;
	timer: ReturnType<typeof setTimeout>;
	highlight: ReturnType<typeof setTimeout>;
	target: EventTarget | null;
	scroller: HTMLElement | null;
	axis: Axis | null;
	lastX: number;
	lastY: number;
	lastTime: number;
	velocity: number;
	dragging: boolean;
};
type Request = { name: string; through: number; theme: string; emoji: string; revision: number };

const DEVICE_WIDTH = 393;
const DEVICE_HEIGHT = 852;
const MIN_TARGET = 30;
const LONG_PRESS_MS = 450;
const MAX_TAP_TRAVEL = 8;
const PRESS_DELAY_MS = 70;
const DECELERATION = 0.995;
const MIN_FLING = 0.02;
const VELOCITY_SMOOTHING = 0.8;
const FLING_WINDOW_MS = 80;
const MAX_FLING = 4;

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
		left.emoji === right.emoji
	);
}

/**
 * One of Discord's real screens, replayed from a capture through core with the running plugins applied.
 * Taps and long presses follow the capture's recorded transitions; drags scroll and fling.
 * @param props The capture, the batch to show, the theme and emoji style, and where a tap navigates.
 * @returns The screen.
 */
export function RealScreen(props: RealScreenProps) {
	const [tree, setTree] = createSignal<PhoenixNode | null>(null);
	const [width, setWidth] = createSignal(DEVICE_WIDTH);
	const [failure, setFailure] = createSignal<string | null>(null);
	const scale = () => width() / DEVICE_WIDTH;
	let screen: CapturedScreen | null = null;
	let device: HTMLDivElement | undefined;
	let press: Press | null = null;
	let pressed: Element | null = null;
	let fling = 0;
	let motion: Motion | null = null;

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

	function devicePoint(event: PointerEvent): Point {
		const bounds = device?.getBoundingClientRect();

		return {
			x: (event.clientX - (bounds?.left ?? 0)) / scale(),
			y: (event.clientY - (bounds?.top ?? 0)) / scale(),
		};
	}

	function targetAt(x: number, y: number): Element | null {
		if (!device) {
			return null;
		}

		const bounds = device.getBoundingClientRect();
		const hits = document.elementsFromPoint(
			bounds.left + x * scale(),
			bounds.top + y * scale(),
		);
		let element: Element | null =
			hits.find((hit) => device?.contains(hit) && hit !== device) ?? null;

		while (element && element !== device) {
			const rect = element.getBoundingClientRect();

			if (rect.width / scale() >= MIN_TARGET && rect.height / scale() >= MIN_TARGET) {
				return element;
			}

			element = element.parentElement;
		}

		return null;
	}

	function opened(target: Node): boolean {
		const element = target instanceof Element ? target : target.parentElement;
		const found = element?.closest('[data-phoenix-id]');
		const id = found instanceof HTMLElement ? found.dataset.phoenixId : undefined;

		return Boolean(id && props.open?.(id));
	}

	function follow(kind: Transition['kind'], target: EventTarget | null) {
		if (!(target instanceof Node) || (kind === 'tap' && opened(target))) {
			return;
		}

		if (!props.navigate) {
			return;
		}

		const transition = (screen?.flow ?? []).find(
			(candidate) =>
				candidate.from === props.through &&
				candidate.kind === kind &&
				targetAt(candidate.x, candidate.y)?.contains(target),
		);

		if (!transition) {
			return;
		}

		motion = kind === 'long' ? 'sheet' : transition.to < transition.from ? 'pop' : 'push';
		props.navigate(transition.to);
	}

	function pointerDown(event: PointerEvent) {
		cancelAnimationFrame(fling);

		const target = event.target;
		const point = devicePoint(event);
		const timer = setTimeout(() => {
			release();
			press = null;
			follow('long', target);
		}, LONG_PRESS_MS);
		const highlightTimer = setTimeout(
			() => highlight(targetAt(point.x, point.y)),
			PRESS_DELAY_MS,
		);

		press = {
			x: event.clientX,
			y: event.clientY,
			timer,
			highlight: highlightTimer,
			target,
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
			follow('tap', ended.target);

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

	function show(next: PhoenixNode | null) {
		const kind = motion;

		motion = null;

		function swap() {
			setTree(next);
			flush();
		}

		if (
			!kind ||
			!device ||
			!('startViewTransition' in document) ||
			matchMedia('(prefers-reduced-motion: reduce)').matches
		) {
			swap();

			return;
		}

		document.documentElement.dataset.realMotion = kind;
		void document
			.startViewTransition(swap)
			.finished.finally(() => delete document.documentElement.dataset.realMotion);
	}

	async function render(request: Request) {
		const loaded = await capturedScreen(request.name);

		screen = loaded;

		if (request.revision > 0) {
			await seedDiscord(request.name);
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
		};
	}

	createEffect(current, (request) => {
		setFailure(null);
		render(request)
			.then((result) => {
				if (sameRequest(request, current())) {
					show(result.tree && props.extend ? props.extend(result.tree) : result.tree);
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
				<Show when={tree()}>
					{(root) => (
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
							onContextMenu={(event) => event.preventDefault()}
							role='presentation'
						>
							<For each={layers(root())} keyed={false}>
								{(layer) => <PhoenixScreen node={layer()} />}
							</For>
						</div>
					)}
				</Show>
			</Show>
		</div>
	);
}
