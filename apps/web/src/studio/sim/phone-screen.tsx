import './discord-fonts.css';
import './real-screen.css';
import { ButtonWatch } from '~/studio/judge/button-watch';
import { rememberLayer } from './phone-layout';
import { androidFling, flingTravel } from './android-fling';

import { For, Show, createEffect, createSignal, flush, onCleanup, untrack } from 'solid-js';

import type { DrawSheet } from '~/studio/engine/preview';
import type { PhoneFrame, ScreenNode, SimulatedPhone } from '~/studio/engine/phone';

import { asArranged } from './arrange';
import { nodeOf } from './drawn-nodes';
import { isField, type Field } from './field';
import {
	reach,
	reachedBy,
	scrollOrStretch,
	springBack,
	stretchOf,
	takesThrow,
} from './edge-stretch';
import { pagesOf, turnToPage } from './page-snap';
import { bounceBack, pullOf, scrollOrPull, type Axis } from './list-bounce';
import { PhoneFocus } from './phone-focus';
import { carryScroll, revealRow, scrollToEnd } from './carry-scroll';
import { chatPlace, isSamePlace, type ChatPlace } from './chat-place';
import { PhoenixScreen } from './phoenix-view';
import {
	comeBack,
	drag,
	enter,
	leave as slideAway,
	placeAway,
	settle,
	type Motion,
} from './screen-motion';
import type { PhonePlatform } from '../session';
import { displaySize, type ScreenShape } from '../phone-size';
import { setFadedNode } from './pressed-node';
import { afterPause, cancelFrame, requestFrame } from './phone-window';
import { noteTyped } from './typed-echo';
import { startReplySwipe, type ReplySwipe } from './reply-swipe';
import { liftMedia } from './media-flight';
import { liftSheet, sheetOn, type SheetSlide } from './sheet-slide';
import { hasLinks, linkAt } from './text-links';
import { asksForTouches, TouchArea } from './touch-area';
import type { TouchPhase } from '~/studio/engine/rust/phone-input.gen';
import { screenDirection, type Direction } from './direction';
import { lessMotion } from './less-motion';
import { PhoneKeyboard } from './keyboard/phone-keyboard';
import { keyboardOf } from '~/studio/engine/tools';

export type PhoneScreenProps = {
	phone: SimulatedPhone;
	platform: PhonePlatform;
	shape?: ScreenShape;
	direction?: Direction;
};

type Point = { x: number; y: number };
type Wanted = { message: string; atTop: boolean };
type Press = {
	x: number;
	y: number;
	/** When the finger touched the glass. */
	at: number;
	stopHold: () => void;
	stopHighlight: () => void;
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
	slider: Slider | null;
};
type Slider = { node: number; from: number; steps: number; length: number; value: number };
type PressKind = 'tap' | 'hold';

type Tapped = Point & { at: number };

const DOUBLE_TAP_MS = 300;
const DOUBLE_TAP_REACH = 24;
type Page = { key: number; frame: PhoneFrame; entered: Motion | null };
type Waiting = { key: number; layers: number; done: () => void };

const LONG_PRESS_MS = 500;
const MAX_TAP_TRAVEL = 8;
const DECELERATION = 0.998;
const MIN_FLING = 0.013;
const VELOCITY_SMOOTHING = 0.8;
const FLING_WINDOW_MS = 80;
const MAX_FLING = 4;
const PAINT_DEADLINE_MS = 1000;
const SWIPE_VELOCITY = 0.35;
const SWIPE_SHARE = 1 / 2;
const SHEET_SHARE = 1 / 3;
const SLIDER_THUMB = 38;
const PAGE_SLACK = 1;
const ICON_BUTTON = 48;
const KEYS_HINT =
	'Arrow keys move, Enter presses, Shift+F10 holds, Escape goes back, Tab moves to the text field.';
const COMPOSER = 'composer';
const PICKER_ROUTE = 'emoji';
const MESSAGE_ROW = 'message-row';
const FLOATING = { width: 'fill', height: 'fill', pointerEvents: 'box-none' };

function layers(node: ScreenNode): ScreenNode[] {
	const banners = node.children.filter((child) => child.kind === 'banner');

	if (banners.length > 0) {
		const below = node.children.filter((child) => child.kind !== 'banner');

		return [
			...layers({ ...node, children: below }),
			{ ...node, props: FLOATING, children: banners },
		];
	}

	const filled =
		node.children.length > 1 &&
		node.children.every(
			(child) => child.props.height === 'fill' && child.props.absolute !== true,
		);

	return node.kind === 'view' && filled ? node.children.flatMap(layers) : [node];
}

function pressLook(element: Element): 'faded' | 'lit' | null {
	const props = nodeOf(element)?.props;

	if (props?.pressFeedback === 'none' && !props.worklet) {
		return null;
	}

	const isIcon = props?.worklet && element instanceof HTMLElement;

	return isIcon && element.offsetWidth <= ICON_BUTTON ? 'faded' : 'lit';
}

function idOf(element: Element): number | undefined {
	const node = nodeOf(element) as ScreenNode | undefined;

	return node?.id;
}

function drawnId(element: Element): number | undefined {
	for (let around: Element | null = element; around; around = around.parentElement) {
		const id = idOf(around);

		if (id !== undefined) {
			return id;
		}
	}

	return undefined;
}

function sheetAround(element: HTMLElement, page: HTMLElement, point: Point): boolean {
	if (!element.dataset.sheet) {
		return false;
	}

	const { frame } = JSON.parse(element.dataset.sheet) as DrawSheet;
	const bounds = page.getBoundingClientRect();
	const points = page.offsetWidth / bounds.width;
	const x = (point.x - bounds.left) * points;
	const y = (point.y - bounds.top) * points;

	return x >= frame[0] && x < frame[0] + frame[2] && y >= frame[1] && y < frame[1] + frame[3];
}

/**
 * The simulated phone's screen. It draws the frames the phone sends, moves between its pages as Discord does,
 * and tells the phone what was touched and typed; what that does is decided on the phone.
 * @param props The phone.
 * @returns The screen.
 */
export function PhoneScreen(props: PhoneScreenProps) {
	const [pages, setPages] = createSignal<Page[]>([]);
	const [front, setFront] = createSignal(0);
	const [moving, setMoving] = createSignal(false);
	const size = () => displaySize(props.platform, props.shape);
	const [width, setWidth] = createSignal<number>();
	const scale = () => (width() ?? size().width) / size().width;
	let device: HTMLDivElement | undefined;
	let press: Press | null = null;
	let touching: TouchArea | null = null;
	let pressed: Element | null = null;
	let fling = 0;
	let turning: HTMLElement | null = null;
	let bouncing: { scroller: HTMLElement; axis: Axis } | null = null;
	let left: number | null = null;
	let awaited: Wanted | undefined;
	let toldPlace: ChatPlace | undefined;
	let waiting: Waiting | null = null;
	let lifted: SheetSlide | null = null;
	let uncovering: number | null = null;
	let nextKey = 1;
	let latestMove = 0;
	const elements = new Map<number, HTMLElement>();

	const { phone } = props;

	const nextPage = () =>
		pages().find((page) => page.key === uncovering) ??
		pages().find((page) => page.key === front());
	const frontElement = () => elements.get(front());
	const underPage = () => pages()[pages().findIndex((page) => page.key === front()) - 1];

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
		for (const hit of reachableAt({ x, y })) {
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

		const look = pressed && pressLook(pressed);

		setFadedNode(look === 'faded' && pressed ? (idOf(pressed) ?? null) : null);

		if (look === 'lit') {
			pressed?.classList.add('real-pressed');
		}
	}

	function release() {
		if (!press) {
			return;
		}

		press.stopHold();
		press.stopHighlight();
		highlight(null);
	}

	function keepFrame(frame: number) {
		fling = frame;
	}

	function bounce(scroller: HTMLElement, axis: Axis, velocity?: number) {
		bouncing = { scroller, axis };

		if (props.platform === 'android') {
			springBack(scroller, axis, velocity ?? 0, keepFrame);
		} else {
			bounceBack(scroller, axis, velocity, keepFrame);
		}
	}

	function isPulled(scroller: HTMLElement): boolean {
		return [...pullOf(scroller), ...stretchOf(scroller)].some((pull) => pull !== 0);
	}

	function turnPage(scroller: HTMLElement, velocity: number) {
		turning = scroller;
		turnToPage(scroller, velocity, props.platform, keepFrame, (page) => {
			const node = Number(scroller.dataset.node);

			void phone.happen({ kind: 'page', node, page });
		});
	}

	function isBetweenPages(scroller: HTMLElement): boolean {
		const paged = pagesOf(scroller);

		return paged !== undefined && paged.at < paged.room && paged.at % paged.page > PAGE_SLACK;
	}

	function letScrollerGo(scroller: HTMLElement, axis: Axis, velocity: number) {
		const stretched = stretchOf(scroller).some((stretch) => stretch !== 0);

		if (stretched && takesThrow(scroller, axis, velocity)) {
			bounce(scroller, axis, -velocity);
		} else if (!stretched && isPulled(scroller)) {
			bounce(scroller, axis);
		} else if (axis === 'x' && pagesOf(scroller)) {
			turnPage(scroller, -velocity);
		} else if (velocity !== 0) {
			glide(scroller, axis, velocity);
		}
	}

	function msOf(element: Element | null | undefined, prop: string, fallback: number): number {
		const value = element && nodeOf(element)?.props[prop];

		return typeof value === 'number' ? value : fallback;
	}

	function glideAndroid(scroller: HTMLElement, axis: Axis, velocity: number) {
		const { duration, distance } = androidFling(
			Math.max(-MAX_FLING, Math.min(MAX_FLING, velocity)),
		);
		const start = reachedBy(scroller, axis);
		const began = performance.now();
		let previous = began;
		let last = start;

		function step(now: number) {
			const progress = duration > 0 ? (now - began) / duration : 1;
			const at = start - distance * flingTravel(progress);
			const speed = (at - last) / Math.max(1, now - previous);
			const over = reach(scroller, axis, at);

			previous = now;
			last = at;

			if (over * speed > 0) {
				bounce(scroller, axis, speed);
			} else if (progress < 1) {
				fling = requestFrame(step);
			}
		}

		fling = requestFrame(step);
	}

	function glide(scroller: HTMLElement, axis: Axis, velocity: number) {
		if (props.platform === 'android') {
			glideAndroid(scroller, axis, velocity);
			return;
		}

		let speed = Math.max(-MAX_FLING, Math.min(MAX_FLING, velocity));
		let previous = performance.now();

		function step(now: number) {
			const elapsed = now - previous;

			previous = now;
			speed *= DECELERATION ** elapsed;

			if (Math.abs(speed) < MIN_FLING) {
				return;
			}

			const size = axis === 'y' ? scroller.clientHeight : scroller.clientWidth;
			const room = (axis === 'y' ? scroller.scrollHeight : scroller.scrollWidth) - size;
			const at = axis === 'y' ? scroller.scrollTop : scroller.scrollLeft;
			const wanted = at - speed * elapsed;

			if (axis === 'y') {
				scroller.scrollTop = wanted;
			} else {
				scroller.scrollLeft = wanted;
			}

			if (wanted < 0 || wanted > room) {
				bounce(scroller, axis, -speed);

				return;
			}

			fling = requestFrame(step);
		}

		fling = requestFrame(step);
	}

	function hitsAt({ x, y }: Point): Element[] {
		const root = device;

		return root
			? root.ownerDocument
					.elementsFromPoint(x, y)
					.filter((hit) => hit !== root && root.contains(hit))
			: [];
	}

	function isScrim(element: Element): boolean {
		return element instanceof HTMLElement && element.dataset.scrim !== undefined;
	}

	function reachableAt(point: Point): Element[] {
		const hits = hitsAt(point);
		const scrim = hits.findIndex(isScrim);

		return scrim < 0 ? hits : hits.slice(0, scrim);
	}

	function takes(element: Element, kind: PressKind): boolean {
		const id = idOf(element);
		const frame = nextPage()?.frame;

		return (
			id !== undefined && Boolean((kind === 'tap' ? frame?.taps : frame?.holds)?.includes(id))
		);
	}

	function pressable(point: Point): Element | null {
		const target = hitsAt(point).find(
			(hit) => isScrim(hit) || takes(hit, 'tap') || takes(hit, 'hold'),
		);

		return target && !isScrim(target) && !isField(target) ? target : null;
	}

	const [tabbed, setTabbed] = createSignal(false);
	const focus = new PhoneFocus({
		page: () => untrack(frontElement),
		route: () => untrack(frontRoute),
		idOf: drawnId,
	});

	const [typingInto, setTypingInto] = createSignal<Field | undefined>();
	const frontRoute = () => pages().find((page) => page.key === front())?.frame.route ?? '';
	const keyboardShown = () => (frontRoute().startsWith(PICKER_ROUTE) ? undefined : typingInto());

	function isComposer(target: EventTarget | null): target is Field {
		return isField(target) && nodeOf(target)?.props.accessibilityId === COMPOSER;
	}

	function focusIn({ target }: FocusEvent) {
		if (target === device) {
			focus.arrive();

			return;
		}

		if (target instanceof HTMLElement) {
			focus.entered(target);
			setTabbed(true);
		}

		if (isComposer(target)) {
			setTypingInto(target);
		}
	}

	function focusOut({ target, relatedTarget }: FocusEvent) {
		if (relatedTarget instanceof Node && !device?.contains(relatedTarget)) {
			focus.gone();
		} else if (target instanceof HTMLElement) {
			focus.left(target, relatedTarget);
		}

		setTabbed(relatedTarget instanceof Node && device?.contains(relatedTarget) === true);

		if (target === typingInto() && !isComposer(relatedTarget)) {
			setTypingInto(undefined);
		}
	}

	createEffect(
		() => (keyboardShown() ? keyboardOf(props.platform).height : 0),
		(height) => {
			if (phone.on) {
				void phone.tool('phone_keyboard', height).catch(() => undefined);
			}
		},
	);

	function composerField(): Field | undefined {
		return [...(frontElement()?.querySelectorAll<Field>('input, textarea') ?? [])].findLast(
			(input) => nodeOf(input)?.props.accessibilityId === COMPOSER,
		);
	}

	function coverId(): number | undefined {
		const cover = [...(frontElement()?.querySelectorAll('[data-scrim]') ?? [])].at(-1);

		return cover && idOf(cover);
	}

	function goBack() {
		const node = coverId();

		void phone.happen(node === undefined ? { kind: 'back' } : { kind: 'dismiss', node });
	}

	function pressElement(element: HTMLElement, kind: PressKind) {
		const node = drawnId(element);
		const { link } = element.dataset;

		if (node === undefined || element.getAttribute('aria-disabled') === 'true') {
			return;
		}

		if (link !== undefined) {
			void phone.happen({ kind: 'link', node, link, text: element.textContent });
		} else if (isScrim(element)) {
			dismiss(element);
		} else if (takes(element, kind)) {
			void phone.happen({ kind, nodes: [node] });
		}
	}

	function nudge(element: HTMLElement, key: string): boolean {
		const slider = nodeOf(element)?.kind === 'slider' ? nodeOf(element) : undefined;
		const node = idOf(element);
		const step = { ArrowLeft: -1, ArrowRight: 1 }[key];

		if (!slider || node === undefined || step === undefined) {
			return false;
		}

		const from = Number(slider.props.value ?? 0);
		const value = Math.min(Number(slider.props.steps ?? 1), Math.max(0, from + step));

		if (value !== from) {
			void phone.happen({ kind: 'slide', node, value });
		}

		return true;
	}

	function answersKey(element: HTMLElement, { key, shiftKey }: KeyboardEvent): boolean {
		if (key === 'ContextMenu' || (key === 'F10' && shiftKey)) {
			pressElement(element, 'hold');
		} else if (key === 'Enter' || key === ' ') {
			pressElement(element, 'tap');
		} else if (key === 'Escape') {
			goBack();
		} else {
			return nudge(element, key) || focus.move(key, element);
		}

		return true;
	}

	function fieldKey(event: KeyboardEvent, field: Field) {
		const node = idOf(field);

		if (event.key === 'Escape' && !event.isComposing) {
			event.preventDefault();
			event.stopPropagation();
			focus.arrive();
		} else if (
			event.key === 'Enter' &&
			!event.shiftKey &&
			!event.isComposing &&
			node !== undefined
		) {
			event.preventDefault();
			void phone.happen({ kind: 'submit', node });
		}
	}

	function keyDown(event: KeyboardEvent) {
		const { target } = event;

		if (isField(target)) {
			fieldKey(event, target);
		} else if (
			target instanceof HTMLElement &&
			target.matches('[data-stop]') &&
			!event.metaKey &&
			!event.ctrlKey &&
			!event.altKey &&
			answersKey(target, event)
		) {
			event.preventDefault();
			event.stopPropagation();
		}
	}

	function clicked({ detail, target }: MouseEvent) {
		if (detail === 0 && target instanceof HTMLElement && !isField(target)) {
			const stop = target.closest<HTMLElement>('[data-stop], [data-scrim]');

			if (stop) {
				pressElement(stop, 'tap');
			}
		}
	}

	function typed({ target }: InputEvent) {
		if (isField(target)) {
			const node = idOf(target);

			noteTyped(target);

			if (node !== undefined) {
				void phone.happen({ kind: 'type', node, text: target.value });
			}
		}
	}

	function linkedTexts(point: Point): Element[] {
		const hits = reachableAt(point);
		const below = hits.findIndex((hit) => takes(hit, 'tap'));

		return (below < 0 ? hits : hits.slice(0, below)).filter(hasLinks);
	}

	async function followLink(point: Point): Promise<boolean> {
		for (const hit of linkedTexts(point)) {
			const found = await linkAt(hit, point);
			const node = idOf(hit);

			if (found && node !== undefined) {
				void phone.happen({ kind: 'link', node, ...found });

				return true;
			}
		}

		return false;
	}

	let lastTap: Tapped | undefined;

	function isSecondTap(point: Point): boolean {
		const now = performance.now();
		const twice =
			lastTap !== undefined &&
			now - lastTap.at < DOUBLE_TAP_MS &&
			Math.hypot(point.x - lastTap.x, point.y - lastTap.y) < DOUBLE_TAP_REACH;

		lastTap = twice ? undefined : { ...point, at: now };

		return twice;
	}

	const buttonWatch = new ButtonWatch({
		root: (page) => elements.get(page),
		taps: (key) => pages().find((page) => page.key === key)?.frame.taps ?? [],
	});

	function follow(kind: PressKind, point: Point, at = performance.now()) {
		const reachable = reachableAt(point);
		const target = reachable.find((hit) => takes(hit, kind));
		const page = frontElement();

		if (isField(target)) {
			target.focus();
		} else if (target && nodeOf(target)?.props.accessibilityHidden === true) {
			reachable.find(isField)?.focus();
		}

		if (target) {
			const nodes = reachable.map(idOf).filter((id) => id !== undefined);
			const button = idOf(target);

			if (kind === 'tap' && button !== undefined) {
				buttonWatch.tapped(front(), button, point, at);
			}

			void phone.happen({ kind, nodes });

			return;
		}

		const cover = hitsAt(point)[reachable.length];

		if (kind === 'tap' && !cover) {
			const nodes = reachable.map(idOf).filter((id) => id !== undefined);

			void phone.happen({ kind: 'row', nodes, twice: isSecondTap(point) });

			return;
		}

		if (
			kind === 'tap' &&
			page &&
			cover instanceof HTMLElement &&
			!sheetAround(cover, page, point)
		) {
			dismiss(cover);
		}
	}

	function dismiss(cover: Element | undefined) {
		const node = cover && idOf(cover);

		void phone.happen(node === undefined ? { kind: 'back' } : { kind: 'dismiss', node });
	}

	function touchAreaAt(point: Point): TouchArea | null {
		for (const element of reachableAt(point)) {
			const identifier = nodeOf(element)?.props.accessibilityId;

			if (asksForTouches(identifier)) {
				return new TouchArea(identifier, element, scale());
			}
		}

		return null;
	}

	function touch(phase: TouchPhase, event: PointerEvent): boolean {
		if (!touching) {
			return false;
		}

		const finger = touching.follow(phase, event);

		if (finger) {
			void phone.happen({ kind: 'touch', area: touching.area, fingers: [finger] });
		}

		if (touching.isOver) {
			touching = null;
		}

		return true;
	}

	function pointerDown(event: PointerEvent) {
		if (!press && !touching) {
			touching = touchAreaAt({ x: event.clientX, y: event.clientY });
		}

		if (touching && event.isTrusted) {
			device?.setPointerCapture(event.pointerId);
		}

		if (touch('down', event)) {
			return;
		}

		cancelFrame(fling);

		const point = { x: event.clientX, y: event.clientY };
		const held = reachableAt(point).find((hit) => takes(hit, 'hold'));
		const target = pressable(point);
		const stopHold = afterPause(
			() => {
				if (!held) {
					return;
				}

				release();
				press = null;
				follow('hold', point);
			},
			msOf(held, 'longPressDuration', LONG_PRESS_MS),
		);
		const stopHighlight = afterPause(
			() => {
				if (press) {
					highlight(target);
				}
			},
			msOf(target, 'pressDelay', 0),
		);

		press = {
			x: event.clientX,
			y: event.clientY,
			at: event.timeStamp,
			stopHold,
			stopHighlight,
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
			slider: sliderAt(point),
		};

		if (event.isTrusted) {
			device?.setPointerCapture(event.pointerId);
		}
	}

	function sliderAt(point: Point): Slider | null {
		const hit = reachableAt(point).find((element) => nodeOf(element)?.kind === 'slider');
		const node = hit && (nodeOf(hit) as ScreenNode | undefined);

		if (!hit || !node) {
			return null;
		}

		const from = Number(node.props.value ?? 0);
		const length = hit.getBoundingClientRect().width / scale() - SLIDER_THUMB;

		return { node: node.id, from, steps: Number(node.props.steps ?? 1), length, value: from };
	}

	function slide(slider: Slider, distance: number) {
		const moved = Math.round(slider.from + (distance / slider.length) * slider.steps);
		const value = Math.min(slider.steps, Math.max(0, moved));

		if (value !== slider.value) {
			slider.value = value;
			void phone.happen({ kind: 'slide', node: slider.node, value });
		}
	}

	function answerAt(point: Point): Press['answering'] {
		const page = frontElement();
		const row = hitsAt(point).find((hit) => nodeOf(hit)?.props.accessibilityId === MESSAGE_ROW);
		const message = row && nodeOf(row)?.props.key;

		if (!page || !row || moving() || typeof message !== 'string') {
			return null;
		}

		return { swipe: startReplySwipe(page, row, composerField() ?? null), message };
	}

	function letGo({ swipe, message }: NonNullable<Press['answering']>) {
		if (swipe.end()) {
			void phone.happen({ kind: 'reply', message });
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

		if (current.slider && current.axis === 'x') {
			return true;
		}

		current.slider = null;
		current.scroller = scrollerAt(current.x, current.y, current.axis);

		if (current.axis === 'x' && !current.scroller && dx < 0) {
			current.answering = answerAt(current);
		}

		const page = frontElement();

		if (!page || moving() || !underPage()) {
			return true;
		}

		const inSheet = isPushedInSheet(page);

		if (current.axis === 'x' && !current.scroller && dx > 0 && inSheet) {
			current.sheet = lift(page, 'x');
		} else if (current.axis === 'x' && !current.scroller && dx > 0 && !sheetOn(page)) {
			current.page = page;
			setMoving(true);
			flush();
		}

		if (current.axis === 'y' && dy > 0 && !inSheet && !current.scroller?.scrollTop) {
			current.sheet = lift(page, 'y');
		}

		return true;
	}

	function isPushedInSheet(page: HTMLElement): boolean {
		const shown = pages().find(({ key }) => elements.get(key) === page);

		return shown?.entered === 'push' && page.querySelector('[data-sheet]') !== null;
	}

	function slideOf(page: HTMLElement, motion: Motion): SheetSlide | null {
		if (motion === 'sheet' || motion === 'grow') {
			return lift(page, 'y');
		}

		return isPushedInSheet(page) ? lift(page, 'x') : null;
	}

	function placeOfPage(page: HTMLElement): number {
		return pages().findIndex(({ key }) => elements.get(key) === page);
	}

	function isViewer(page: HTMLElement): boolean {
		return pages()[placeOfPage(page)]?.entered === 'grow';
	}

	function liftViewer(page: HTMLElement): SheetSlide | null {
		const under = pages()[placeOfPage(page) - 1];
		const below = under && elements.get(under.key);

		return below ? liftMedia(page, below) : null;
	}

	function lift(page: HTMLElement, axis: Axis): SheetSlide | null {
		lifted?.remove();
		lifted = isViewer(page) ? liftViewer(page) : liftSheet(page, axis);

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

	function uncover(under: Page, away: () => void) {
		left = pages().find((page) => page.key === front())?.frame.page ?? null;
		setPages((current) => current.slice(0, current.indexOf(under) + 1));
		setFront(under.key);
		setMoving(false);
		flush();
		putDown();
		away();
	}

	function endSheetDrag(sheet: SheetSlide, travel: number, velocity: number) {
		const under = underPage();
		const cover = frontElement()?.querySelector('[data-scrim]') ?? undefined;
		const node = cover && idOf(cover);
		const leaves =
			under &&
			(velocity > SWIPE_VELOCITY ||
				(travel > sheet.length * (sheet.axis === 'x' ? 1 / 2 : SHEET_SHARE) &&
					velocity >= 0));
		const move = ++latestMove;
		const arrived = leaves ? sheet.leave(travel, velocity) : sheet.comeBack(travel, velocity);

		void arrived.then(() => {
			if (move !== latestMove) {
				return;
			}

			if (leaves) {
				uncover(
					under,
					() =>
						void phone.happen(
							node === undefined || sheet.axis === 'x'
								? { kind: 'back' }
								: { kind: 'dismiss', node },
						),
				);
			} else {
				setMoving(false);
				putDown();
			}
		});
	}

	function endSwipe(page: HTMLElement, travel: number, velocity: number) {
		const under = underPage();
		const leaves =
			under &&
			(velocity > SWIPE_VELOCITY || (travel > size().width * SWIPE_SHARE && velocity >= 0));
		const move = ++latestMove;

		if (!leaves) {
			void comeBack(page, travel).then(() => {
				if (move === latestMove) {
					settle(page);
					setMoving(false);
				}
			});

			return;
		}

		void slideAway(page, 'push', travel).then(() => {
			if (move !== latestMove) {
				return;
			}

			uncover(under, () => void phone.happen({ kind: 'back' }));
		});
	}

	function pointerMove(event: PointerEvent) {
		if (touch('move', event)) {
			return;
		}

		if (!press || (!press.dragging && !startDrag(press, event))) {
			return;
		}

		const axis = press.axis ?? 'y';
		const delta =
			(axis === 'y' ? event.clientY - press.lastY : event.clientX - press.lastX) / scale();
		const elapsed = Math.max(1, event.timeStamp - press.lastTime);

		press.velocity =
			press.velocity * (1 - VELOCITY_SMOOTHING) + (delta / elapsed) * VELOCITY_SMOOTHING;

		if (press.slider) {
			slide(press.slider, (event.clientX - press.x) / scale());
		} else if (press.answering) {
			press.answering.swipe.move(press.x / scale() - event.clientX / scale());
		} else if (press.sheet) {
			press.travel = Math.max(0, press.travel + delta);
			press.sheet.move(press.travel);
		} else if (press.page) {
			press.travel = Math.max(0, press.travel + delta);
			drag(press.page, press.travel);
		} else if (press.scroller) {
			const move = props.platform === 'android' ? scrollOrStretch : scrollOrPull;

			move(press.scroller, axis, -delta);
		}

		press.lastX = event.clientX;
		press.lastY = event.clientY;
		press.lastTime = event.timeStamp;
	}

	function pointerUp(event: PointerEvent) {
		if (touch('up', event)) {
			return;
		}

		if (!press) {
			return;
		}

		release();

		const ended = press;

		press = null;

		if (!ended.dragging && bouncing && isPulled(bouncing.scroller)) {
			bounce(bouncing.scroller, bouncing.axis);

			return;
		}

		if (!ended.dragging && turning && isBetweenPages(turning)) {
			turnPage(turning, 0);

			return;
		}

		if (!ended.dragging) {
			const point = { x: ended.x, y: ended.y };

			if (linkedTexts(point).length > 0) {
				void followLink(point).then(
					(followed) => followed || follow('tap', point, ended.at),
				);
			} else {
				follow('tap', point, ended.at);
			}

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

		if (ended.scroller && ended.axis) {
			letScrollerGo(ended.scroller, ended.axis, still ? 0 : ended.velocity);
		}
	}

	function pointerCancel(event: PointerEvent) {
		if (touch('up', event)) {
			return;
		}

		release();

		press?.answering?.swipe.end();

		if (press?.sheet) {
			endSheetDrag(press.sheet, press.travel, -1);
		}

		if (press?.page) {
			endSwipe(press.page, press.travel, -1);
		}

		if (press?.scroller && press.axis) {
			letScrollerGo(press.scroller, press.axis, 0);
		}

		press = null;
	}

	function reveal({ message, atTop }: Wanted, behavior: ScrollBehavior): boolean {
		const row = [...(frontElement()?.querySelectorAll<HTMLElement>('*') ?? [])].find(
			(element) => nodeOf(element)?.props.key === message,
		);

		if (row) {
			revealRow(row, atTop, behavior);
		}

		return row !== undefined;
	}

	function painted(key: number) {
		buttonWatch.painted(key);
		requestFrame(() => {
			if (awaited && reveal(awaited, 'instant')) {
				awaited = undefined;
			}

			tellPlace();
		});

		if (key === front() && !moving()) {
			focus.keepSoon();
		}

		if (waiting?.key === key) {
			waiting.layers -= 1;

			if (waiting.layers <= 0) {
				waiting.done();
			}
		}
	}

	function untilPainted(page: Page): Promise<void> {
		return new Promise((done) => {
			const stopWaiting = afterPause(done, PAINT_DEADLINE_MS);

			waiting = {
				key: page.key,
				layers: layers(page.frame.tree).length,
				done: () => {
					stopWaiting();
					waiting = null;
					done();
				},
			};
		});
	}

	function rests(key: number): boolean {
		const shown = moving() ? pages().slice(-2) : pages().filter((page) => page.key === front());

		return !shown.some((page) => page.key === key);
	}

	function land(key: number) {
		uncovering = null;
		setPages((current) => current.slice(0, current.findIndex((page) => page.key === key) + 1));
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

	function replace(key: number, frame: PhoneFrame) {
		setPages((current) =>
			current.map((page) => (page.key === key ? { ...page, frame } : page)),
		);
		flush();
	}

	function newPage(frame: PhoneFrame, entered: Motion | null): Page {
		return { frame, key: nextKey++, entered };
	}

	async function open(frame: PhoneFrame, entered: Motion) {
		const page = newPage(frame, entered);
		const below = frontElement();
		const move = ++latestMove;
		const drawn = untilPainted(page);

		setMoving(true);
		setPages((current) => [...current, page]);
		setFront(page.key);
		flush();

		const element = elements.get(page.key);

		if (!element) {
			return;
		}

		placeAway(element, entered);
		await drawn;

		if (move !== latestMove) {
			return;
		}

		if (entered === 'sheet' && below) {
			carryScroll(below, element);
		}

		const sheet = slideOf(element, entered);

		await (sheet ? sheet.enter() : enter(element, entered, below ?? undefined));

		if (move === latestMove) {
			elements.forEach(settle);
			putDown();
			setMoving(false);
			flush();
		}
	}

	async function close(page: Page, leaving: Page, fresh: boolean) {
		const element = elements.get(leaving.key);
		const kind = leaving.entered ?? 'push';
		const move = ++latestMove;

		uncovering = page.key;
		setMoving(true);

		const drawn = fresh ? untilPainted(page) : Promise.resolve();

		setPages((current) => [
			...current.slice(0, current.findIndex((one) => one.key === page.key) + 1),
			...(current.some((one) => one.key === page.key) ? [] : [page]),
			leaving,
		]);
		flush();
		await drawn;

		if (move === latestMove && element) {
			const sheet = slideOf(element, kind);

			await (sheet ? sheet.leave(0) : slideAway(element, kind, 0, elements.get(page.key)));
		}

		if (move === latestMove) {
			elements.forEach(settle);
			land(page.key);
			putDown();
		}
	}

	function tellPlace() {
		const page = frontElement();
		const place = page && chatPlace(page);

		if (place && !isSamePlace(place, toldPlace)) {
			toldPlace = place;
			void phone.happen({
				kind: 'scrolled',
				away: place.away,
				past_new: place.pastNew,
				top: place.top ?? null,
				bottom: place.bottom ?? null,
			});
		}
	}

	function startOver(frame: PhoneFrame) {
		const page = newPage(frame, frame.motion);

		setPages([page]);
		setFront(page.key);
		flush();
	}

	function show(frame: PhoneFrame) {
		const current = nextPage();

		if (frame.page === left) {
			return;
		}

		left = null;

		if (!current) {
			startOver(frame);

			return;
		}

		if (current.frame.page === frame.page) {
			replace(current.key, frame);

			return;
		}

		finishMove();

		const known = pages().find((page) => page.frame.page === frame.page);
		const still = lessMotion();

		if (frame.depth === 0 && !known) {
			setPages([{ ...current, frame, entered: null }]);
			flush();
		} else if (known) {
			replace(known.key, frame);

			const page = { ...known, frame };

			if (still) {
				land(page.key);
			} else {
				void close(page, current, false);
			}
		} else if (frame.depth > current.frame.depth && frame.motion && !still) {
			void open(frame, frame.motion);
		} else if (frame.depth > current.frame.depth) {
			const page = newPage(frame, frame.motion);

			setPages((before) => [...before, page]);
			setFront(page.key);
			flush();
		} else if (frame.depth < current.frame.depth) {
			void close(newPage(frame, frame.motion), current, true);
		} else {
			replace(current.key, frame);
		}
	}

	onCleanup(
		phone.onFrame((frame) => {
			if (!phone.past) {
				show(frame);
			}

			requestFrame(() => {
				phone.drawn();
				tellPlace();
			});
		}),
	);

	onCleanup(
		phone.onEffect((effect) => {
			const page = frontElement();

			if (effect.kind === 'composer' && effect.sent === true && page) {
				scrollToEnd(page);
				composerField()?.focus();
			}

			if (effect.kind === 'composer' && effect.focus === true) {
				requestFrame(() => composerField()?.focus());
			}

			if (effect.kind === 'reveal') {
				const wanted = { message: String(effect.message), atTop: effect.edge === 'start' };

				awaited = reveal(wanted, 'smooth') ? undefined : wanted;
			}
		}),
	);

	queueMicrotask(() => {
		if (phone.frame) {
			show(phone.frame);
			requestFrame(() => phone.drawn());
		}
	});

	createEffect(
		() => phone.past,
		(past, before) => {
			const shown = past ?? phone.frame;

			if (shown && (past || before)) {
				finishMove();
				startOver(shown);
			}
		},
	);

	createEffect(
		() => phone.on,
		(on) => {
			if (!on) {
				finishMove();
				setPages([]);
				flush();
			} else if (phone.frame && pages().length === 0) {
				show(phone.frame);
				requestFrame(() => phone.drawn());
			}
		},
	);

	createEffect(
		() => [front(), moving()] as const,
		([, isMoving]) => {
			if (!isMoving) {
				focus.keepSoon();
			}
		},
	);

	createEffect(pages, (shown) => {
		const kept = new Set(shown.map((page) => page.key));

		for (const key of elements.keys()) {
			if (!kept.has(key)) {
				elements.delete(key);
			}
		}
	});

	function measure(element: HTMLDivElement) {
		const observer = new ResizeObserver(() => setWidth(element.clientWidth || undefined));

		observer.observe(element);
	}

	return (
		<div
			class={['real-screen', { 'less-motion': lessMotion() }]}
			ref={measure}
			dir={props.direction ?? screenDirection()}
		>
			<Show
				when={!phone.failure}
				fallback={<p class='real-screen-failure'>{phone.failure}</p>}
			>
				<Show when={pages().length > 0}>
					<div
						class='real-screen-device'
						ref={(element) => {
							device = element;
							element.addEventListener('scroll', tellPlace, {
								capture: true,
								passive: true,
							});
							element.addEventListener('focusin', focusIn);
							element.addEventListener('focusout', focusOut);
						}}
						style={{
							width: `${size().width}px`,
							height: `${size().height}px`,
							scale: String(scale()),
						}}
						onPointerDown={pointerDown}
						onPointerMove={pointerMove}
						onPointerUp={pointerUp}
						onPointerCancel={pointerCancel}
						onKeyDown={keyDown}
						onInput={typed}
						onContextMenu={(event) => event.preventDefault()}
						onClick={clicked}
						role='group'
						aria-label='Phone screen'
						aria-description={KEYS_HINT}
						tabindex={tabbed() ? -1 : 0}
					>
						<For each={pages()} keyed={(page) => page.key}>
							{(page) => {
								return (
									<div
										class={[
											'real-page',
											{
												front: page().key === front(),
												resting: rests(page().key),
											},
										]}
										ref={(element) => elements.set(page().key, element)}
									>
										<For
											each={layers(asArranged(page().frame.tree))}
											keyed={false}
										>
											{(layer, index) => (
												<PhoenixScreen
													node={layer()}
													scene={`${page().key}:${page().frame.page}`}
													painted={() => painted(page().key)}
													resting={rests(page().key)}
													spoken={page().frame.spoken}
													laidOut={(tree, frames) => {
														const layout = { tree, frames };

														rememberLayer(index, layout);
														buttonWatch.laidOut(
															page().key,
															index,
															layout,
														);
													}}
												/>
											)}
										</For>
									</div>
								);
							}}
						</For>
						<Show when={keyboardShown()}>
							{(field) => <PhoneKeyboard platform={props.platform} field={field()} />}
						</Show>
					</div>
				</Show>
			</Show>
		</div>
	);
}
