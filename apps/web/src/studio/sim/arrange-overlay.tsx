import { cancelFrame, phoneBody, phoneWindow, requestFrame } from './phone-window';
import type { JSX } from '@solidjs/web';
import { Portal } from '@solidjs/web';
import { For, Show, createEffect, createSignal } from 'solid-js';

import type { ScreenNode } from '~/studio/engine/phone';
import type { Session } from '~/studio/session';
import type { PlacedNode } from '~/studio/why';

import { placeEdit } from '~/studio/place';

import {
	arranged,
	draggedProps,
	handlesOf,
	parentOf,
	setArranged,
	wantsOf,
	type Handle,
} from './arrange';
import { arranging } from './inspecting';
import { elementOf, outline, outlinedFrames, seenAt } from './phoenix-inspector';
import { nodeOf } from './drawn-nodes';

type Selected = { placed: PlacedNode; node: ScreenNode; parent: ScreenNode | undefined };
type Point = { x: number; y: number };
type Drag = { handle: Handle; start: Point; scale: number; size: DOMRect; pointer: number };

const FRAME_WAIT_MS = 1500;
const FOUND_AGAIN_MS = 80;
const LOOKS = 40;
const KEYS_REST_MS = 500;
const FAR_STEP = 8;
const NOTE_GAP = 10;
const ARROWS: Record<string, Point | undefined> = {
	ArrowLeft: { x: -1, y: 0 },
	ArrowRight: { x: 1, y: 0 },
	ArrowUp: { x: 0, y: -1 },
	ArrowDown: { x: 0, y: 1 },
};
const NAMES: Record<Handle, string> = {
	body: 'Move this element',
	right: 'Change its width',
	bottom: 'Change its height',
	corner: 'Change its size',
};

function wait(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function handlePoint(handle: Handle, frame: DOMRect): string {
	const x = handle === 'bottom' ? frame.left + frame.width / 2 : frame.right;
	const y = handle === 'right' ? frame.top + frame.height / 2 : frame.bottom;

	return `left:${x}px;top:${y}px`;
}

/**
 * Lets an element the addon inserted be moved and resized on the phone, and writes the result into the addon's code.
 * @param props The session whose code is edited, and the drawn phone.
 * @returns The phone, with handles around the chosen element while arranging.
 */
export function ArrangeOverlay(props: { session: Session; children: JSX.Element }) {
	const [selected, setSelected] = createSignal<Selected | null>(null);
	const [frames, setFrames] = createSignal<DOMRect[]>([]);
	const [frame, setFrame] = createSignal<DOMRect | null>(null);
	const [note, setNote] = createSignal('');
	let root: HTMLDivElement | undefined;
	let drag: Drag | null = null;
	let nudge: Point = { x: 0, y: 0 };
	let nudged: ReturnType<typeof setTimeout> | undefined;
	let saving = false;
	let nudgedFrom = new DOMRect();

	function clear() {
		clearTimeout(nudged);
		nudge = { x: 0, y: 0 };
		drag = null;
		setSelected(null);
		setArranged(null);
		setNote('');
	}

	function measure() {
		const shown = selected();
		const element = shown && root && elementOf(root, shown.node.id);

		setFrame(element?.getBoundingClientRect() ?? null);
		setFrames(shown ? outlinedFrames(root, new Set(shown.placed.nodes)) : []);
	}

	async function choose(point: Point, wanted?: number): Promise<boolean> {
		const element = seenAt(phoneWindow().document, point.x, point.y);
		const id = element && (nodeOf(element) as ScreenNode | undefined)?.id;

		if (id === undefined) {
			return false;
		}

		const { placed } = await props.session.control.why(id);
		const drawn = placed && root && elementOf(root, placed.node);
		const node = drawn && (nodeOf(drawn) as ScreenNode | undefined);
		const tree = props.session.control.phone.frame?.tree;

		if (!placed || !node || !tree || (wanted !== undefined && placed.offset !== wanted)) {
			return false;
		}

		setSelected({ placed, node, parent: parentOf(tree, node.id) });

		return true;
	}

	function nextFrame(): Promise<void> {
		return new Promise((resolve) => {
			const stop = props.session.control.phone.onFrame(() => done());
			const timer = setTimeout(done, FRAME_WAIT_MS);

			function done() {
				clearTimeout(timer);
				stop();
				resolve();
			}
		});
	}

	async function save() {
		const shown = selected();
		const held = arranged();
		const where = frame();
		const wants = shown && held ? wantsOf(shown.node.props, held.props) : [];

		if (!shown || !where || wants.length === 0) {
			setArranged(null);
			return;
		}

		const reply = placeEdit(props.session.source, shown.placed.offset, wants);

		if ('refused' in reply) {
			setArranged(null);
			setNote(reply.refused);
			return;
		}

		saving = true;
		const drawn = nextFrame();
		await props.session.runSource(reply.source);
		await drawn;
		setArranged(null);
		setSelected(null);

		const center = { x: where.left + where.width / 2, y: where.top + where.height / 2 };

		for (let look = 0; look < LOOKS; look += 1) {
			await wait(FOUND_AGAIN_MS);

			if (await choose(center, reply.offset)) {
				break;
			}
		}

		setNote(reply.shared ? 'Other places use the same constant, so they changed too' : '');
		saving = false;
	}

	function pull(handle: Handle, by: Point, size: { width: number; height: number }) {
		const shown = selected();

		if (shown) {
			setArranged({
				node: shown.node.id,
				props: draggedProps(shown.node, size, handle, by, shown.parent),
			});
		}
	}

	function scaleOf(shown: Selected): number {
		const element = root && elementOf(root, shown.node.id);
		const width = element?.getBoundingClientRect().width ?? 0;

		return element && element.offsetWidth > 0 && width > 0 ? width / element.offsetWidth : 1;
	}

	function grab(event: PointerEvent & { currentTarget: HTMLElement }, handle: Handle) {
		const shown = selected();
		const size = frame();

		if (!shown || !size || saving) {
			return;
		}

		event.preventDefault();
		event.currentTarget.setPointerCapture(event.pointerId);
		event.currentTarget.focus();
		setNote('');
		drag = {
			handle,
			start: { x: event.clientX, y: event.clientY },
			scale: scaleOf(shown),
			size,
			pointer: event.pointerId,
		};
	}

	function move(event: PointerEvent) {
		if (!drag || event.pointerId !== drag.pointer) {
			return;
		}

		const { handle, start, scale, size } = drag;
		pull(
			handle,
			{ x: (event.clientX - start.x) / scale, y: (event.clientY - start.y) / scale },
			{ width: size.width / scale, height: size.height / scale },
		);
	}

	function drop(event: PointerEvent) {
		if (!drag || event.pointerId !== drag.pointer) {
			return;
		}

		drag = null;
		void save();
	}

	function press(event: KeyboardEvent, handle: Handle) {
		const shown = selected();
		const size = frame();
		const arrow = ARROWS[event.key];

		if (event.key === 'Escape') {
			clear();
			return;
		}

		if (!arrow || !shown || !size || saving) {
			return;
		}

		event.preventDefault();
		const step = event.shiftKey ? FAR_STEP : 1;
		const scale = scaleOf(shown);
		nudge = { x: nudge.x + arrow.x * step, y: nudge.y + arrow.y * step };

		if (!arranged()) {
			nudgedFrom = size;
		}

		pull(handle, nudge, {
			width: nudgedFrom.width / scale,
			height: nudgedFrom.height / scale,
		});
		clearTimeout(nudged);
		nudged = setTimeout(() => {
			nudge = { x: 0, y: 0 };
			void save();
		}, KEYS_REST_MS);
	}

	function pick(event: PointerEvent) {
		if (!arranging()) {
			return;
		}

		event.preventDefault();
		event.stopPropagation();

		if (event.type !== 'pointerdown' || saving) {
			return;
		}

		clear();
		void choose({ x: event.clientX, y: event.clientY });
	}

	createEffect(arranging, (on) => {
		if (!on) {
			clear();
			return;
		}

		let request = requestFrame(function follow() {
			measure();
			request = requestFrame(follow);
		});

		return () => cancelFrame(request);
	});

	function listen(element: HTMLDivElement) {
		root = element;

		for (const kind of ['pointerdown', 'pointerup', 'click', 'touchstart'] as const) {
			element.addEventListener(kind, pick as EventListener, { capture: true });
		}
	}

	const others = () => (selected()?.placed.nodes.length ?? 1) - 1;
	const said = () =>
		note() || (others() > 0 ? `The same code makes ${others()} more, which change too` : '');

	return (
		<div class={['phoenix-inspected', { arranging: arranging() }]} ref={listen}>
			{props.children}
			<Portal mount={phoneBody()}>
				<Show when={selected() !== null && frame()}>
					{(where) => (
						<>
							<For each={frames()}>
								{(each) => <div class='phoenix-outline' style={outline(each)} />}
							</For>
							<For
								each={['body' as Handle, ...handlesOf(selected()!.node)]}
								keyed={(handle) => handle}
							>
								{(handle) => (
									<button
										type='button'
										class={
											handle() === 'body'
												? 'arrange-body'
												: `arrange-handle ${handle()}`
										}
										style={
											handle() === 'body'
												? outline(where())
												: handlePoint(handle(), where())
										}
										aria-label={NAMES[handle()]}
										onPointerDown={(event) => grab(event, handle())}
										onPointerMove={move}
										onPointerUp={drop}
										onPointerCancel={clear}
										onKeyDown={(event) => press(event, handle())}
									/>
								)}
							</For>
							<Show when={said()}>
								<div
									class='arrange-note'
									role='status'
									style={`left:${where().left}px;top:${where().bottom + NOTE_GAP}px`}
								>
									{said()}
								</div>
							</Show>
						</>
					)}
				</Show>
			</Portal>
		</div>
	);
}
