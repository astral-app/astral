import { For, Show, createEffect, createSignal, onCleanup } from 'solid-js';

import { setShaderMoment } from '~/studio/sim/shader-problem';
import { Button } from '~/ui';

import { edit } from './editable';
import { CHECKED_S, checkFlashes, flashText, type FlashReport } from './flash-check';
import { FASTEST, type Shader } from './shader';

const AFTER_TYPING_MS = 1500;

type Looked = { report?: FlashReport; note?: string };

function percent(seconds: number): string {
	return `${(Math.min(seconds, CHECKED_S) / CHECKED_S) * 100}%`;
}

/**
 * Where the shader flashes too often, on a timeline of its first minute, and how fast it may run.
 * @param props The shader.
 * @returns The panel, which looks again after every change.
 */
export function FlashPanel(props: { shader: Shader }) {
	const [looked, setLooked] = createSignal<Looked>({});
	const [busy, setBusy] = createSignal(false);
	let waiting: ReturnType<typeof setTimeout> | undefined;
	let asked = 0;

	async function look(code: string, speed: number) {
		const turn = ++asked;

		setBusy(true);

		const found = await checkFlashes(code, speed).then(
			(report): Looked =>
				report
					? { report }
					: {
							note: 'This browser has no WebGPU, so the shader is only checked in the pull request.',
						},
			(error: Error): Looked => ({ note: error.message }),
		);

		if (turn === asked) {
			setLooked(found);
			setBusy(false);
		}
	}

	createEffect(
		() => [props.shader.code, props.shader.speed] as const,
		([code, speed]) => {
			clearTimeout(waiting);
			waiting = setTimeout(() => void look(code, speed), AFTER_TYPING_MS);
		},
	);
	onCleanup(() => {
		clearTimeout(waiting);
		asked += 1;
	});

	const flashes = () => looked().report?.flashes ?? [];
	const safeSpeed = () => looked().report?.safeSpeed;

	return (
		<div class='flash-panel' role='status' aria-busy={busy() ? 'true' : 'false'}>
			<div class='flash-timeline'>
				<For each={flashes().filter(({ from_s }) => from_s < CHECKED_S)}>
					{(flashing) => (
						<button
							type='button'
							title={flashText(flashing)}
							style={{
								left: percent(flashing.from_s),
								width: percent(flashing.to_s - flashing.from_s),
							}}
							onClick={() => setShaderMoment({ seconds: flashing.from_s })}
						/>
					)}
				</For>
			</div>
			<Show when={looked().note}>{(note) => <p>{note()}</p>}</Show>
			<Show when={looked().report}>
				<Show when={flashes()[0]} fallback={<p>Within the published limit.</p>}>
					{(flashing) => (
						<p class='shader-problem'>
							{flashText(flashing())}. More than three can trigger a seizure, so the
							studio does not publish it.
						</p>
					)}
				</Show>
				<Show when={safeSpeed()} fallback={<p>It flashes too often at every speed.</p>}>
					{(speed) => (
						<p>
							{speed() === FASTEST
								? 'It stays within the limit at every speed. '
								: `The highest speed within the limit is ${speed().toFixed(1)}. `}
							<Show when={props.shader.speed > speed()}>
								<Button
									variant='secondary'
									size='sm'
									onClick={() =>
										edit(props.shader, (shader) => (shader.speed = speed()))
									}
								>
									Slow it down to {speed().toFixed(1)}
								</Button>
							</Show>
						</p>
					)}
				</Show>
			</Show>
			<Show when={busy()}>
				<p>Looking for flashes…</p>
			</Show>
		</div>
	);
}
