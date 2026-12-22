import { createSignal, onSettled, Show } from 'solid-js';

import { Segmented } from '~/ui';

import {
	hookLine,
	screenFraction,
	typedKey,
	TypingBuffer,
	type HookMatch,
	type MirrorMode,
	type PickedView,
} from './mirror-pick';
import type { Session } from './session';

type MirrorViewProps = {
	session: Session;
	height: number;
	reveal: (line: number) => void;
};

type Pick = { view: PickedView; hook: HookMatch | undefined; tapped: boolean };

const MODES = [
	{ value: 'pick', label: 'Pick' },
	{ value: 'control', label: 'Control' },
];

function percent(fraction: number): string {
	return `${(fraction * 100).toFixed(3)}%`;
}

/**
 * Shows the paired phone's live screen beside the simulated one. Pick finds the code behind a view; Control taps and types on the phone.
 * @param props The session, the height to match the simulated phone and how to show a source line.
 * @returns The mirror.
 */
export function MirrorView(props: MirrorViewProps) {
	let canvas: HTMLCanvasElement | undefined;
	const [mode, setMode] = createSignal<MirrorMode>('pick');
	const [pick, setPick] = createSignal<Pick | undefined>();
	const [missed, setMissed] = createSignal(false);
	const typing = new TypingBuffer((text) => props.session.typeOnPhone(text));

	onSettled(() => {
		const mirror = canvas && props.session.openMirror(canvas);

		return () => mirror?.close();
	});

	function pointOf(event: MouseEvent) {
		return (
			canvas && screenFraction(canvas.getBoundingClientRect(), event.clientX, event.clientY)
		);
	}

	async function choose(event: MouseEvent) {
		const point = pointOf(event);

		if (!point) {
			return;
		}

		const tapping = mode() === 'control';
		await typing.flush();
		const view = await (
			tapping ? props.session.tapAt(point.x, point.y) : props.session.viewAt(point.x, point.y)
		).catch(() => undefined);
		const hook = view && !tapping ? hookLine(props.session.source, view.path) : undefined;

		setMissed(!view);
		setPick(view && { view, hook, tapped: tapping });

		if (hook) {
			props.reveal(hook.line);
		}
	}

	function keyDown(event: KeyboardEvent) {
		const text = mode() === 'control' ? typedKey(event) : undefined;

		if (text) {
			event.preventDefault();
			typing.add(text);
		}
	}

	function paste(event: ClipboardEvent) {
		const text = mode() === 'control' ? event.clipboardData?.getData('text/plain') : undefined;

		if (text) {
			event.preventDefault();
			typing.add(text);
		}
	}

	return (
		<figure class='device-mirror' style={{ height: `${props.height}px` }}>
			<Segmented
				class='pg-seg'
				aria-label='What a click on the real phone does'
				options={MODES}
				value={mode()}
				onValueChange={(value) => value && setMode(value as MirrorMode)}
			/>
			<div class='mirror-screen'>
				<canvas
					ref={(element) => (canvas = element)}
					tabindex={0}
					class={{ controlling: mode() === 'control' }}
					aria-label={
						mode() === 'control'
							? "The paired phone's screen; click to tap it and type to write in its composer"
							: "The paired phone's screen; click a view to find the code that names it"
					}
					onClick={(event) => void choose(event)}
					onKeyDown={keyDown}
					onPaste={paste}
				/>
				<Show when={pick()}>
					{(shown) => (
						<div
							class='mirror-picked'
							style={{
								left: percent(shown().view.frame[0]),
								top: percent(shown().view.frame[1]),
								width: percent(shown().view.frame[2]),
								height: percent(shown().view.frame[3]),
							}}
						/>
					)}
				</Show>
			</div>
			<figcaption>
				<Show
					when={pick()}
					fallback={missed() ? 'Nothing identifiable is drawn there' : 'Real phone'}
				>
					{(shown) => (
						<>
							<Show when={shown().tapped}>
								<span>Tapped</span>
							</Show>
							<code>
								{shown().view.identifier ?? shown().view.kind ?? 'Unnamed view'}
							</code>
							<Show when={!shown().tapped}>
								<Show
									when={shown().hook}
									fallback={
										<span class='mirror-hook'>
											No line in this addon names it
										</span>
									}
								>
									{(hook) => (
										<button
											type='button'
											class='mirror-hook'
											onClick={() => props.reveal(hook().line)}
										>
											Line {hook().line}
										</button>
									)}
								</Show>
							</Show>
						</>
					)}
				</Show>
			</figcaption>
		</figure>
	);
}
