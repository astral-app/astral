import { cancelFrame, requestFrame } from './phone-window';
import { For, Show, createEffect, createSignal } from 'solid-js';

import type { PhoneControl } from '~/studio/phone-control';
import { drawnNodes, renderOps, type DrawnNode } from '~/studio/debugging/render-ops';
import {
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

/**
 * Frame rate, frame times, the phone's frames per second and how much each changes, drawn over the phone.
 * @param props The phone the overlay measures.
 * @returns The overlay, while it is turned on.
 */
export function PerfOverlay(props: { control: PhoneControl }) {
	const [sample, setSample] = createSignal<PerfSample>();
	const [bars, setBars] = createSignal<number[]>([]);
	const [lastChanged, setLastChanged] = createSignal<number>();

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

			if (flashing()) {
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
				<label class='perf-flash'>
					<input
						type='checkbox'
						checked={flashing()}
						onChange={(event) => {
							setFlashing(event.currentTarget.checked);
							setFlashedNodes(new Set<number>());
						}}
					/>
					Flash updates
				</label>
			</div>
		</Show>
	);
}
