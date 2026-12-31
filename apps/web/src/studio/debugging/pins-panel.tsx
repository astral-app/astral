import { For, Show, createEffect, createSignal, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { type PinTarget, argumentText, readings, returnedText } from './pins';

const LOOK_MS = 300;
const EDIT_MS = 400;

type PinsPanelProps = { session: Session; reveal: (line: number, path: string) => void };

function targetText(target: PinTarget): string {
	return `${target.name}(${[...target.parameters, ...(target.takes_more ? ['…'] : [])].join(', ')})`;
}

/**
 * Pins a real call of a function and makes it again after every edit.
 * @param props The session, and how to jump to a line of a file.
 * @returns The panel.
 */
export function PinsPanel(props: PinsPanelProps) {
	const pins = props.session.pins;
	const control = props.session.control;
	const [targets, setTargets] = createSignal<PinTarget[]>([]);
	const [chosen, setChosen] = createSignal(0);
	const target = () => targets()[chosen()] ?? targets()[0];
	const path = () => props.session.openPath;

	createEffect(
		() => ({ open: path(), text: props.session.textOf(path()) }),
		({ open, text }) => {
			let isGone = false;

			const list = async () => {
				const found = open.endsWith('.lua')
					? await control.functionsOf(text).catch(() => [])
					: [];

				if (!isGone) {
					setTargets(found.map((entry) => ({ ...entry, path: open })));
				}
			};

			void list();

			return () => {
				isGone = true;
			};
		},
	);

	createEffect(
		() => props.session.code,
		() => {
			const timer = setTimeout(() => void pins.edited(), EDIT_MS);

			return () => clearTimeout(timer);
		},
	);

	onSettled(() => {
		const timer = setInterval(() => void pins.look(), LOOK_MS);

		return () => clearInterval(timer);
	});

	async function pin() {
		const wanted = target();

		if (wanted) {
			await pins.wait(wanted).catch((error: Error) => {
				props.session.deviceNotice = error.message;
			});
		}
	}

	async function save() {
		props.session.deviceNotice = await props.session.savePinnedTest();
	}

	return (
		<div class='pins-panel'>
			<div class='console-row'>
				<select
					class='pg-input'
					aria-label='The function to pin a call of'
					onChange={(event) => setChosen(event.currentTarget.selectedIndex)}
				>
					<For each={targets()} fallback={<option>No function in {path()}</option>}>
						{(entry) => <option>{targetText(entry)}</option>}
					</For>
				</select>
				<Button
					variant='secondary'
					size='sm'
					disabled={!target() || !control.phone.on}
					onClick={() => void pin()}
				>
					Pin this call
				</Button>
				<Show when={pins.pin || pins.waiting}>
					<Button variant='secondary' size='sm' onClick={() => pins.clear()}>
						{pins.waiting ? 'Stop waiting' : 'Unpin'}
					</Button>
				</Show>
				<Show when={pins.pin}>
					<Button variant='secondary' size='sm' onClick={() => void save()}>
						Save as test
					</Button>
				</Show>
			</div>
			<div role='status'>
				<Show when={pins.waiting}>
					{(wanted) => (
						<p>
							Use the phone so the plugin calls <code>{wanted().name}</code>. The
							studio copies what it was called with.
						</p>
					)}
				</Show>
				<Show when={pins.problem}>{(problem) => <p>{problem()}</p>}</Show>
			</div>
			<Show
				when={pins.pin}
				fallback={
					<Show when={!pins.waiting && !pins.problem}>
						<p class='console-muted'>
							Pin a real call of a function to see its values beside the code after
							every edit. The call runs on a second phone, so nothing on yours
							changes.
						</p>
					</Show>
				}
			>
				{(pinned) => (
					<>
						<p>
							<button
								class='pins-name'
								type='button'
								onClick={() =>
									props.reveal(pinned().target.line, pinned().target.path)
								}
							>
								{pinned().target.name}
							</button>{' '}
							<Show
								when={pinned().call.arguments.length > 0}
								fallback='was called without anything.'
							>
								was called with
							</Show>
						</p>
						<For each={pinned().call.arguments}>
							{(argument) => <pre class='console-pre'>{argumentText(argument)}</pre>}
						</For>
						<Show when={pinned().target.takes_more}>
							<p class='console-muted'>
								Further values it was given are not part of the pin.
							</p>
						</Show>
						<Show
							when={pins.made}
							fallback={
								<Show when={pins.running}>
									<p>Calling it…</p>
								</Show>
							}
						>
							{(made) => (
								<div aria-busy={pins.running ? 'true' : 'false'}>
									<p>
										{made().error === null ? 'It gives back' : 'It fails with'}
									</p>
									<pre class='console-pre' data-made={made().error ?? 'fine'}>
										{returnedText(made())}
									</pre>
									<Show when={Object.keys(made().calls).length > 0}>
										<p class='console-muted'>
											On the second phone it called{' '}
											{Object.keys(made().calls).join(', ')}.
										</p>
									</Show>
									<Show when={readings(pinned(), made()).length > 0}>
										<p>
											It can also read these, which are not part of the pin:
										</p>
										<For each={readings(pinned(), made())}>
											{(reading) => (
												<p class='console-muted'>
													<code>
														{reading.name} = {reading.now}
													</code>
													<Show when={reading.before !== reading.now}>
														{' '}
														(was <code>{reading.before}</code> when
														pinned)
													</Show>
												</p>
											)}
										</For>
									</Show>
								</div>
							)}
						</Show>
					</>
				)}
			</Show>
		</div>
	);
}
