import { cancelFrame, requestFrame } from './phone-window';
import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';

import type { PhoneControl } from '~/studio/phone-control';
import { redrawReasons, redraws } from '~/studio/debugging/redraws';
import { drawnNodes, renderOps, type DrawnNode } from '~/studio/debugging/render-ops';
import {
	type Flashing,
	type PerfSample,
	flashing,
	hudShown,
	isSlowFrame,
	setFlashedNodes,
	setFlashing,
	summarize,
} from './perf-hud';

const WINDOW_MS = 500;
const BARS = 48;
const BAR_SCALE_MS = 50;
const REDRAW_WINDOW_MS = 10_000;
const REASONS = 3;
const FLASH_MS = 600;

/**
 * Frame rate, frame times, the phone's frames per second and how much each changes, drawn over the phone.
 * @param props The phone the overlay measures.
 * @returns The overlay, while it is turned on.
 */
export function PerfOverlay(props: { control: PhoneControl }) {
	const [sample, setSample] = createSignal<PerfSample>();
	const [bars, setBars] = createSignal<number[]>([]);
	const [lastChanged, setLastChanged] = createSignal<number>();

	const entries = () => (hudShown() ? props.control.activity.entries : []);
	const since = createMemo(() => (entries().at(-1)?.at ?? 0) - REDRAW_WINDOW_MS);
	const recent = createMemo(() => redraws(entries(), since()));
	const reasons = createMemo(() => redrawReasons(entries(), since()).slice(0, REASONS));
	const newest = createMemo(() => recent().at(-1)?.id ?? 0);
	let flashed = 0;

	createEffect(newest, (id) => {
		const fresh = recent().filter((redraw) => redraw.id > flashed);
		flashed = id;

		if (flashing() !== 'astral' || fresh.length === 0) {
			return;
		}

		setFlashedNodes(new Set(fresh.flatMap((redraw) => redraw.nodes)));
		const timer = setTimeout(() => setFlashedNodes(new Set<number>()), FLASH_MS);

		return () => clearTimeout(timer);
	});

	function choose(kind: Flashing, on: boolean) {
		setFlashing(on ? kind : null);
		setFlashedNodes(new Set<number>());
	}

	createEffect(hudShown, (shown) => {
		if (!shown) {
			setFlashedNodes(new Set<number>());
			return;
		}

		let intervals: number[] = [];
		let simFrames = 0;
		let changed = 0;
		let drawn: Map<number, DrawnNode> | undefined;
		let last = performance.now();
		let windowStart = last;
		let painting = requestFrame(paint);

		function paint(now: number) {
			const interval = now - last;
			last = now;
			intervals.push(interval);
			setBars((kept) => [...kept, interval].slice(-BARS));

			if (now - windowStart >= WINDOW_MS) {
				setSample(summarize(intervals, (now - windowStart) / 1000, simFrames, changed));
				intervals = [];
				simFrames = 0;
				changed = 0;
				windowStart = now;
			}

			painting = requestFrame(paint);
		}

		const stopFrames = props.control.phone.onFrame((frame) => {
			const now = drawnNodes(frame.tree);
			const ops = drawn ? renderOps(drawn, now) : [];
			drawn = now;
			simFrames += 1;
			changed += ops.length;

			if (ops.length > 0) {
				setLastChanged(ops.length);
			}

			if (flashing() === 'everything') {
				setFlashedNodes(
					new Set(ops.filter((op) => op.op !== 'remove').map((op) => op.node)),
				);
			}
		});

		return () => {
			cancelFrame(painting);
			stopFrames();
		};
	});

	return (
		<Show when={hudShown()}>
			<div class='perf-overlay' role='status' aria-label='Performance'>
				<Show when={sample()}>
					{(shown) => (
						<dl>
							<dt>Frame rate</dt>
							<dd>{shown().fps} fps</dd>
							<dt>Frame time</dt>
							<dd>
								{shown().frameMs} ms · worst {shown().worstMs}
							</dd>
							<dt>Phone frames</dt>
							<dd>{shown().simFrames} per second</dd>
							<dt>Nodes changed</dt>
							<dd>{shown().changed} per frame</dd>
							<dt>Last change</dt>
							<dd>
								{lastChanged() === undefined
									? 'none yet'
									: `${lastChanged()} nodes`}
							</dd>
						</dl>
					)}
				</Show>
				<div class='perf-bars' aria-hidden='true'>
					<For each={bars()} keyed={false}>
						{(interval) => (
							<span
								class={{ slow: isSlowFrame(interval()) }}
								style={{
									height: `${Math.min(100, (interval() / BAR_SCALE_MS) * 100)}%`,
								}}
							/>
						)}
					</For>
				</div>
				<div class='perf-redraws'>
					<strong>astral's redraws, last 10 s: {recent().length}</strong>
					<For each={reasons()} keyed={false}>
						{(reason) => (
							<p>
								{reason().times}× {reason().label}
								{reason().line ? `, ${reason().line}` : ''}: {reason().parts} parts
								asked, {reason().changed} changed
							</p>
						)}
					</For>
				</div>
				<label class='perf-flash'>
					<input
						type='checkbox'
						checked={flashing() === 'astral'}
						onChange={(event) => choose('astral', event.currentTarget.checked)}
					/>
					Flash what astral redraws
				</label>
				<label class='perf-flash'>
					<input
						type='checkbox'
						checked={flashing() === 'everything'}
						onChange={(event) => choose('everything', event.currentTarget.checked)}
					/>
					Flash every update
				</label>
			</div>
		</Show>
	);
}
