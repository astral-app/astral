import { Show, createSignal, onSettled } from 'solid-js';

import { Segmented } from '~/ui';

import { type AndroidSetup, androidRoutes, updateRoute } from './android-routes';
import { type RelatedApps, installedDiscord } from './installed-app';
import { RouteCard } from './route-card';

const SETUPS: { value: AndroidSetup; label: string }[] = [
	{ value: 'stock', label: 'No' },
	{ value: 'xposed', label: 'Yes, with Vector' },
];
const QUESTION = 'Is your phone rooted?';

/**
 * Asks whether the phone is rooted, then shows how to install astral on it. A phone that already has the patched app sees how to update it instead.
 * @returns The section.
 */
export function AndroidGuide() {
	const [setup, setSetup] = createSignal<AndroidSetup>('stock');
	const [installed, setInstalled] = createSignal<string>();

	onSettled(() => {
		void installedDiscord(navigator as Navigator & RelatedApps).then(setInstalled);
	});

	const route = () => {
		const discord = installed();

		return discord === undefined ? androidRoutes[setup()] : updateRoute(discord);
	};

	return (
		<section class='guide' id='android' aria-labelledby='android-guide-heading'>
			<div class='section-head'>
				<h2 id='android-guide-heading'>
					{installed() === undefined ? 'Install on Android' : 'Update on Android'}
				</h2>
				<p>
					{installed() === undefined
						? 'One answer, then the steps and what Android’s errors mean.'
						: 'The steps and what Android’s errors mean.'}
				</p>
			</div>

			<Show when={installed() === undefined}>
				<div class='guide-questions'>
					<div class='guide-question'>
						<p>{QUESTION}</p>
						<Segmented
							aria-label={QUESTION}
							options={SETUPS}
							value={setup()}
							onValueChange={(value) => value && setSetup(value as AndroidSetup)}
						/>
					</div>
				</div>
			</Show>

			<RouteCard route={route()} />
		</section>
	);
}
