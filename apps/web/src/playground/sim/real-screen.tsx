import './discord-fonts.css';
import './real-screen.css';

import { For, Show, createEffect, createSignal, flush, onCleanup } from 'solid-js';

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
import { comeBack, drag, enter, leave as slideAway, placeAway, settle } from './screen-motion';
import { startReplySwipe, type ReplySwipe } from './reply-swipe';
import { liftSheet, sheetOn, type SheetSlide } from './sheet-slide';
import type { RealCut } from './screen-cuts';

export type RealScreenProps = {
	name: string;
	through: number;
	theme?: string;
	emoji?: string;
	navigate?: (route: string) => void;
	revision?: number;
	extend?: (name: string, tree: PhoenixNode) => PhoenixNode;
	open?: (id: string) => boolean;
	mirror?: MirrorView;
	send?: (content: string) => boolean;
	draft?: (drafting: boolean) => void;
	under?: RealCut;
	replies?: boolean;
	reply?: (message: string) => void;
	hold?: (message: string) => void;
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
	page: HTMLElement | null;
	sheet: SheetSlide | null;
	travel: number;
	answering: { swipe: ReplySwipe; message: string } | null;
};
type Shown = { scene: string; tree: PhoenixNode };
type Page = Shown & { key: number; entered: Motion | null };
type Waiting = { key: number; layers: number; done: () => void };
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
const PREPARE_DELAY_MS = 120;
const SWIPE_VELOCITY = 0.35;
const SWIPE_DISTANCE = DEVICE_WIDTH / 2;
const SHEET_SHARE = 1 / 3;
const COMPOSER = 'composer';
const MESSAGE_ROW = 'message-row';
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
	const [pages, setPages] = createSignal<Page[]>([]);
	const [front, setFront] = createSignal(0);
	const [moving, setMoving] = createSignal(false);
	const [width, setWidth] = createSignal(DEVICE_WIDTH);
	const [failure, setFailure] = createSignal<string | null>(null);
	const scale = () => width() / DEVICE_WIDTH;
	let device: HTMLDivElement | undefined;
	let press: Press | null = null;
	let pressed: Element | null = null;
	let fling = 0;
	let motion: Motion | null = null;
	let goingBack = false;
	let waiting: Waiting | null = null;
	let lifted: SheetSlide | null = null;
	let uncovering: number | null = null;
	let nextKey = 1;
	let latestMove = 0;
	let arrival: Promise<void> = Promise.resolve();
	let preparing: ReturnType<typeof setTimeout> | undefined;
	const elements = new Map<number, HTMLElement>();

	const frontPage = () => pages().find((page) => page.key === front());
	const nextPage = () => pages().find((page) => page.key === uncovering) ?? frontPage();
	const frontElement = () => elements.get(front());
	const underPage = () => pages()[pages().findIndex((page) => page.key === front()) - 1];

	onCleanup(() => clearTimeout(preparing));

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
		goingBack = route === BACK;
		props.navigate?.(route);
	}

	function isComposer(element: EventTarget | null): element is HTMLInputElement {
		return (
			element instanceof HTMLInputElement &&
			nodeOf(element)?.props.accessibilityId === COMPOSER
		);
	}

	function sendDraft() {
		const composer = composerField();

		if (composer && props.send?.(composer.value)) {
			for (const scroller of frontElement()?.querySelectorAll('.phoenix-gpu-scroller') ??
				[]) {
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

		const message = node && id === MESSAGE_ROW && node.props.key;

		if (kind === 'long' && typeof message === 'string') {
			props.hold?.(message);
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
			page: null,
			sheet: null,
			travel: 0,
			answering: null,
		};

		if (event.isTrusted) {
			device?.setPointerCapture(event.pointerId);
		}
	}

	function composerField(): HTMLInputElement | undefined {
		return [...(frontElement()?.querySelectorAll('input') ?? [])].find(isComposer);
	}

	function answerAt(point: Point): Press['answering'] {
		const page = frontElement();
		const row = hitsAt(point).find((hit) => nodeOf(hit)?.props.accessibilityId === MESSAGE_ROW);
		const message = row && nodeOf(row)?.props.key;

		if (!page || !row || !props.replies || moving() || typeof message !== 'string') {
			return null;
		}

		return { swipe: startReplySwipe(page, row, composerField() ?? null), message };
	}

	function letGo({ swipe, message }: NonNullable<Press['answering']>) {
		if (swipe.end()) {
			props.reply?.(message);
			composerField()?.focus();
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

		if (current.axis === 'x' && !current.scroller && dx < 0) {
			current.answering = answerAt(current);
		}

		const page = frontElement();

		if (!page || moving() || !props.under) {
			return true;
		}

		if (current.axis === 'x' && !current.scroller && dx > 0 && !sheetOn(page)) {
			current.page = page;
			setMoving(true);
			flush();
		}

		if (current.axis === 'y' && dy > 0 && !current.scroller?.scrollTop && underPage()) {
			current.sheet = lift(page);
		}

		return true;
	}

	function lift(page: HTMLElement): SheetSlide | null {
		lifted?.remove();
		lifted = liftSheet(page);

		if (lifted) {
			setMoving(true);
			flush();
		}

		return lifted;
	}

	function putDown() {
		lifted?.remove();
		lifted = null;
	}

	function uncover(under: Page) {
		setPages([under]);
		setFront(under.key);
		setMoving(false);
		flush();
		putDown();
		leave(BACK, null);
	}

	function endSheetDrag(sheet: SheetSlide, travel: number, velocity: number) {
		const under = underPage();
		const leaves =
			under &&
			(velocity > SWIPE_VELOCITY || (travel > sheet.height * SHEET_SHARE && velocity >= 0));
		const move = ++latestMove;
		const arrived = leaves ? sheet.leave(travel) : sheet.comeBack(travel);

		void arrived.then(() => {
			if (move !== latestMove) {
				return;
			}

			if (leaves) {
				uncover(under);
			} else {
				setMoving(false);
				putDown();
			}
		});
	}

	function endSwipe(page: HTMLElement, travel: number, velocity: number) {
		const under = underPage();
		const leaves =
			under && (velocity > SWIPE_VELOCITY || (travel > SWIPE_DISTANCE && velocity >= 0));
		const move = ++latestMove;

		if (!leaves) {
			void comeBack(page, travel, DEVICE_WIDTH).then(() => {
				if (move === latestMove) {
					settle(page);
					setMoving(false);
				}
			});

			return;
		}

		void slideAway(page, 'push', travel, DEVICE_WIDTH).then(() => {
			if (move !== latestMove) {
				return;
			}

			uncover(under);
		});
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

		if (press.answering) {
			press.answering.swipe.move(press.x / scale() - event.clientX / scale());
		} else if (press.sheet) {
			press.travel = Math.max(0, press.travel + delta);
			press.sheet.move(press.travel);
		} else if (press.page) {
			press.travel = Math.max(0, press.travel + delta);
			drag(press.page, press.travel);
		} else if (press.scroller && axis === 'y') {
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

		if (ended.answering) {
			letGo(ended.answering);

			return;
		}

		const still = event.timeStamp - ended.lastTime >= FLING_WINDOW_MS;

		if (ended.sheet) {
			endSheetDrag(ended.sheet, ended.travel, still ? 0 : ended.velocity);

			return;
		}

		if (ended.page) {
			endSwipe(ended.page, ended.travel, still ? 0 : ended.velocity);

			return;
		}

		if (ended.scroller && ended.axis && !still) {
			glide(ended.scroller, ended.axis, ended.velocity);
		}
	}

	function pointerCancel() {
		release();

		press?.answering?.swipe.end();

		if (press?.sheet) {
			endSheetDrag(press.sheet, press.travel, -1);
		}

		if (press?.page) {
			endSwipe(press.page, press.travel, -1);
		}

		press = null;
	}

	function painted(key: number) {
		if (waiting?.key === key) {
			waiting.layers -= 1;

			if (waiting.layers <= 0) {
				waiting.done();
			}
		}
	}

	function untilPainted(page: Page): Promise<void> {
		return new Promise((done) => {
			const timer = setTimeout(done, PAINT_DEADLINE_MS);

			waiting = {
				key: page.key,
				layers: layers(page.tree).length,
				done: () => {
					clearTimeout(timer);
					waiting = null;
					done();
				},
			};
		});
	}

	function land(key: number) {
		uncovering = null;
		setPages((current) => current.filter((page) => page.key === key));
		setFront(key);
		setMoving(false);
		flush();
	}

	function finishMove() {
		latestMove += 1;
		waiting = null;
		elements.forEach(settle);

		if (moving()) {
			land(uncovering ?? front());
		}

		putDown();
	}

	function replace(key: number, next: Shown) {
		setPages((current) =>
			current.map((page) => (page.key === key ? { ...page, ...next } : page)),
		);
		flush();
	}

	function newPage(next: Shown, entered: Motion | null): Page {
		return { ...next, key: nextKey++, entered };
	}

	function underScene(): string | undefined {
		const cut = props.under;

		return cut && sceneOf({ ...current(), name: cut.name, through: cut.cut });
	}

	async function open(next: Shown, entered: Motion) {
		const page = newPage(next, entered);
		const previous = front();
		const move = ++latestMove;
		const drawn = untilPainted(page);

		setMoving(true);
		setPages((current) => [...current, page]);
		setFront(page.key);
		flush();

		const element = elements.get(page.key);

		if (element) {
			placeAway(element, entered);
			await drawn;
		}

		if (move === latestMove && element) {
			const sheet = entered === 'sheet' ? lift(element) : null;

			await (sheet ? sheet.enter() : enter(element, entered));
		}

		if (move === latestMove && element) {
			settle(element);
			putDown();
			setPages((current) =>
				current.filter(
					(candidate) =>
						candidate.key === page.key ||
						(candidate.key === previous && candidate.scene === underScene()),
				),
			);
			setMoving(false);
			flush();
		}
	}

	async function close(next: Shown, leaving: Page, kind: Motion) {
		const element = elements.get(leaving.key);
		const ready = underPage();
		const page = ready?.scene === next.scene ? { ...ready, ...next } : newPage(next, null);
		const move = ++latestMove;

		uncovering = page.key;
		setMoving(true);

		if (page.key === ready?.key) {
			setPages([page, leaving]);
			flush();
		} else {
			const drawn = untilPainted(page);

			setPages([page, leaving]);
			flush();
			await drawn;
		}

		if (move === latestMove && element) {
			const sheet = kind === 'sheet' ? lift(element) : null;

			await (sheet ? sheet.leave(0) : slideAway(element, kind));
		}

		if (move === latestMove) {
			land(page.key);
			putDown();
		}
	}

	function show(next: Shown | null) {
		const current = nextPage();
		const kind = motion;
		const back = goingBack;
		const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

		motion = null;
		goingBack = false;

		if (!next) {
			finishMove();
			setPages([]);
			flush();
		} else if (current?.scene === next.scene) {
			replace(current.key, next);
		} else if (!current) {
			const page = newPage(next, null);

			setPages([page]);
			setFront(page.key);
			flush();
		} else {
			finishMove();

			if (!kind || still) {
				replace(current.key, next);
			} else if (back) {
				arrival = close(next, current, current.entered ?? kind);
			} else {
				arrival = open(next, kind);
			}
		}
	}

	function prepare(next: Shown) {
		const ready = underPage();

		if (ready) {
			replace(ready.key, next);
		} else {
			setPages((current) => [newPage(next, null), ...current]);
			flush();
		}
	}

	function extended({ name }: Request, tree: PhoenixNode): PhoenixNode {
		return props.extend?.(name, tree) ?? tree;
	}

	function draw(request: Request): Promise<void> {
		return screenRender(request.name, request).then(({ tree }) => {
			if (sameRequest(request, current())) {
				show(tree && { scene: sceneOf(request), tree: extended(request, tree) });
			}
		});
	}

	async function render(request: Request) {
		await capturedScreen(request.name);

		const changes = frontPage() && frontPage()?.scene !== sceneOf(request);

		if (changes) {
			await draw(request);
			await arrival;
		}

		if (!sameRequest(request, current()) || (changes && request.revision === 0)) {
			return;
		}

		if (request.revision > 0) {
			await seedDiscord(
				request.name,
				request.mirror && { through: request.through, mirror: request.mirror },
			);
		}

		await draw(request);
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

	function under(): Request | null {
		const cut = props.under;

		if (!cut || moving() || !frontPage()) {
			return null;
		}

		return { ...current(), name: cut.name, through: cut.cut };
	}

	createEffect(pages, (shown) => {
		const kept = new Set(shown.map((page) => page.key));

		for (const key of elements.keys()) {
			if (!kept.has(key)) {
				elements.delete(key);
			}
		}
	});

	createEffect(under, (request) => {
		clearTimeout(preparing);

		if (!request) {
			return;
		}

		const key = front();

		preparing = setTimeout(() => {
			capturedScreen(request.name)
				.then(() => screenRender(request.name, request))
				.then((result) => {
					const wanted = under();

					if (result.tree && key === front() && wanted && sameRequest(request, wanted)) {
						prepare({ scene: sceneOf(request), tree: extended(request, result.tree) });
					}
				})
				.catch((error: Error) =>
					console.warn(`Failed to prepare the screen ${request.name}:`, error.message),
				);
		}, PREPARE_DELAY_MS);
	});

	createEffect(current, (request) => {
		setFailure(null);
		render(request).catch((error: Error) => setFailure(error.message));
	});

	function measure(element: HTMLDivElement) {
		const observer = new ResizeObserver(() => setWidth(element.clientWidth || DEVICE_WIDTH));

		observer.observe(element);
	}

	return (
		<div class='real-screen' ref={measure}>
			<Show when={!failure()} fallback={<p class='real-screen-failure'>{failure()}</p>}>
				<Show when={pages().length > 0}>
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
						<For each={pages()} keyed={(page) => page.key}>
							{(page) => (
								<div
									class={[
										'real-page',
										{
											front: page().key === front(),
											resting: page().key !== front() && !moving(),
										},
									]}
									ref={(element) => elements.set(page().key, element)}
								>
									<For each={layers(page().tree)} keyed={false}>
										{(layer) => (
											<PhoenixScreen
												node={layer()}
												scene={page().scene}
												painted={() => painted(page().key)}
												resting={page().key !== front() && !moving()}
											/>
										)}
									</For>
								</div>
							)}
						</For>
					</div>
				</Show>
			</Show>
		</div>
	);
}
