import { For, Show, createSignal, onSettled } from 'solid-js';

import { type Moment, causeText, momentTime } from '~/studio/journal';
import type { Session } from '~/studio/session';

import type { Followed } from './way';

const LISTED = 30;
const REFRESH_MS = 1000;

type WayBarProps = { session: Session; shown: Followed | null; triggers: number };

function resultText(shown: Followed, triggers: number): string {
	if (shown.walk.error) {
		return `The code failed: ${shown.walk.error}`;
	}

	if (triggers === 0) {
		return shown.walk.ran.length > 0
			? 'This ran no trigger, only other steps.'
			: 'This ran nothing in main.lua.';
	}

	return `${triggers} ${triggers === 1 ? 'part' : 'parts'} of the flow ran.`;
}

/**
 * Picks something that happened on the phone, whose way Flow then lights.
 * @param props The session, the way that is shown and how many pools it lit.
 * @returns The bar under the flow's tools.
 */
export function WayBar(props: WayBarProps) {
	const [moments, setMoments] = createSignal<Moment[]>([]);
	const way = props.session.flowWay;
	const chosen = () => way.followed?.moment;

	async function refresh() {
		if (props.session.control.phone.on && !document.hidden) {
			const listed = await props.session.control.journal(0).catch(() => []);

			setMoments(listed.toReversed());
		}
	}

	onSettled(() => {
		void refresh();
		const timer = setInterval(() => void refresh(), REFRESH_MS);

		return () => clearInterval(timer);
	});

	return (
		<div class='flow-way'>
			<label>
				Follow{' '}
				<select
					class='pg-input'
					aria-label='The moment to follow'
					onChange={(event) => {
						const moment = Number(event.currentTarget.value);

						if (moment > 0) {
							void way.follow(moment, props.session.source);
						} else {
							way.clear();
						}
					}}
				>
					<option value='0' selected={chosen() === undefined}>
						nothing
					</option>
					<For each={moments().slice(0, LISTED)} keyed={(moment) => moment.id}>
						{(moment) => (
							<option
								value={String(moment().id)}
								selected={moment().id === chosen()}
							>
								{momentTime(moment())} {causeText(moment().cause)}
							</option>
						)}
					</For>
				</select>
			</label>
			<span role='status'>
				<Show when={way.asking}>Trying it again on a second phone… </Show>
				<Show when={way.problem}>{way.problem}</Show>
				<Show when={!way.asking && way.followed}>
					{(followed) => (
						<Show
							when={props.shown}
							fallback={
								<button
									class='flow-tool'
									type='button'
									onClick={() =>
										void way.follow(followed().moment, props.session.source)
									}
								>
									The code changed. Follow it again
								</button>
							}
						>
							{(shown) => (
								<>
									{resultText(shown(), props.triggers)}
									<Show when={shown().missed.length > 0}>
										{' '}
										The second phone could not repeat:{' '}
										{shown().missed.join(', ')}.
									</Show>
								</>
							)}
						</Show>
					)}
				</Show>
			</span>
		</div>
	);
}
