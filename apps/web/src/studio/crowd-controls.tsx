import { For, Show, createSignal, onSettled } from 'solid-js';

import { type ModelAvailability, offlineAvailability } from './ai/offline-model';
import type { PhoneControl } from './phone-control';
import { type CrowdChoice, PACES, SEED_RANGE } from './world-seed';

import { Button, Switch } from '~/ui';

const PACE_LABELS = { calm: 'Calm', normal: 'Normal', busy: 'Busy' };
const NO_MODEL = 'This browser has no on-device model. Chrome on a desktop has one.';

function freshSeed(): number {
	return Math.floor(Math.random() * SEED_RANGE);
}

/**
 * Lets simulated members chat on their own, and sets how lively they are and who writes their words.
 * @param props The phone.
 * @returns The controls.
 */
export function CrowdControls(props: { control: PhoneControl }) {
	const [state, setState] = createSignal<ModelAvailability>('unavailable');
	const [loaded, setLoaded] = createSignal<number>();
	const [problem, setProblem] = createSignal<string>();
	const crowd = () => props.control.crowd;

	onSettled(() => {
		void offlineAvailability().then(setState);
	});

	function change(changes: Partial<CrowdChoice>) {
		props.control.gather({
			seed: freshSeed(),
			pace: 'normal',
			model: false,
			...crowd(),
			...changes,
		});
	}

	async function writeWith(model: boolean) {
		setProblem(undefined);

		if (!model) {
			change({ model: false });

			return;
		}

		try {
			setLoaded(0);
			await props.control.startLines((fraction) => setLoaded(fraction));
			setState('available');
			change({ model: true });
		} catch (error) {
			setProblem(`Failed to start the on-device model: ${(error as Error).message}`);
		} finally {
			setLoaded(undefined);
		}
	}

	return (
		<>
			<div class='console-row'>
				<Switch
					label='Members chat on their own'
					checked={crowd() !== null}
					onCheckedChange={(on) => (on ? change({}) : props.control.gather(null))}
				/>
				<Show when={crowd()}>
					{(chosen) => (
						<>
							<select
								class='pg-input'
								aria-label='How lively'
								value={chosen().pace}
								onChange={(event) =>
									change({
										pace: event.currentTarget.value as CrowdChoice['pace'],
									})
								}
							>
								<For each={PACES}>
									{(pace) => <option value={pace}>{PACE_LABELS[pace]}</option>}
								</For>
							</select>
							<select
								class='pg-input'
								aria-label='Who writes their messages'
								title={state() === 'unavailable' ? NO_MODEL : undefined}
								value={chosen().model ? 'model' : 'written'}
								disabled={loaded() !== undefined}
								onChange={(event) =>
									void writeWith(event.currentTarget.value === 'model')
								}
							>
								<option value='written'>Prepared messages</option>
								<option value='model' disabled={state() === 'unavailable'}>
									On-device model
								</option>
							</select>
							<Button
								variant='secondary'
								size='sm'
								title='The same seed gives the same conversation'
								onClick={() => change({ seed: freshSeed() })}
							>
								Seed {chosen().seed}
							</Button>
						</>
					)}
				</Show>
			</div>
			<Show when={loaded() !== undefined}>
				<progress max={1} value={loaded()} aria-label='Model download' />
			</Show>
			<Show when={problem()}>{(error) => <pre class='console-pre'>{error()}</pre>}</Show>
		</>
	);
}
