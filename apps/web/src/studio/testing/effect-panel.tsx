import { For, Show, createSignal, onCleanup } from 'solid-js';

import type { SimulatedPhone } from '~/studio/engine/phone';
import type { Session } from '~/studio/session';
import { setOutlinedNodes } from '~/studio/sim/outlined-nodes';
import { Button } from '~/ui';

import { describeContrast, findEffect, playEffect, type Effect, type Shown } from './effect';
import { describeAttempt } from './hunt';

type EffectPanelProps = { session: Session; plugin: string };

const SEED = 1;
const MOST_LISTED = 4;

/**
 * Finds the few steps after which a phone with the addon differs from one without it, and does them on the open phone.
 * @param props The session and the id of its addon.
 * @returns The panel.
 */
export function EffectPanel(props: EffectPanelProps) {
	const [shown, setShown] = createSignal<Shown>();
	const [searching, setSearching] = createSignal(false);
	const [playing, setPlaying] = createSignal<number>();
	const [problem, setProblem] = createSignal<string>();
	let spare: SimulatedPhone | undefined;
	let plays = 0;

	function stop() {
		plays += 1;
		setSearching(false);
		setPlaying(undefined);
		spare?.stop();
		spare = undefined;
	}

	onCleanup(() => {
		stop();
		setOutlinedNodes(new Set<number>());
	});

	async function play(effect: Effect) {
		plays += 1;

		const mine = plays;

		setOutlinedNodes(new Set<number>());
		setPlaying(-1);

		try {
			const nodes = await playEffect(
				props.session.control.phone,
				props.plugin,
				effect,
				(step) => {
					if (mine === plays) {
						setPlaying(step);
					}

					return mine === plays;
				},
			);

			if (mine === plays) {
				setOutlinedNodes(new Set(nodes));
			}
		} catch (error) {
			setProblem((error as Error).message);
		} finally {
			if (mine === plays) {
				setPlaying(undefined);
			}
		}
	}

	async function start() {
		setSearching(true);
		setProblem(undefined);
		setShown(undefined);

		try {
			const { phone, plugin } = await props.session.control.spare();

			spare = phone;

			const { found } = await findEffect(phone, plugin, SEED, (now) => {
				if (phone === spare) {
					setShown(now);
				}

				return phone === spare;
			});

			if (phone !== spare) {
				return;
			}

			stop();

			if (found) {
				await play(found);
			}
		} catch (error) {
			if (searching()) {
				setProblem((error as Error).message);
			}

			stop();
		}
	}

	return (
		<div class='tests-crawl'>
			<div class='tests-head'>
				<span>What it does</span>
				<Button
					variant='secondary'
					size='sm'
					disabled={!props.session.control.phone.on}
					onClick={() => (searching() ? stop() : void start())}
				>
					{searching() ? 'Stop' : 'Show me what it does'}
				</Button>
			</div>
			<Show when={problem()}>
				{(text) => <pre class='console-pre tests-error'>{text()}</pre>}
			</Show>
			<Show when={searching() && shown()}>
				{(now) => (
					<p class='console-muted'>
						{now().tries} tries on a phone with the addon and without it
					</p>
				)}
			</Show>
			<Show when={!searching() && shown() && !shown()?.found}>
				<p class='console-muted'>
					Nothing looked different in {shown()?.tries} tries. The addon may need an
					account, an answer from the web or something this phone does not have.
				</p>
			</Show>
			<Show when={shown()?.found}>
				{(effect) => (
					<div class='tests-result'>
						<div class='console-row'>
							<strong>With the addon</strong>
							<Button
								variant='secondary'
								size='sm'
								disabled={playing() !== undefined || searching()}
								onClick={() => void play(effect())}
							>
								Play again
							</Button>
						</div>
						<ul>
							<For each={effect().contrasts.slice(0, MOST_LISTED)}>
								{(contrast) => <li>{describeContrast(contrast)}</li>}
							</For>
						</ul>
						<ol class='console-muted'>
							<For each={describeAttempt(effect().attempt)}>
								{(step, place) => (
									<li>
										{playing() === place() ? <strong>{step}</strong> : step}
									</li>
								)}
							</For>
						</ol>
					</div>
				)}
			</Show>
		</div>
	);
}
