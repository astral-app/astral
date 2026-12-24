import { createSignal } from 'solid-js';

import { Segmented } from '~/ui';

import { type AndroidSetup, androidRoutes } from './android-routes';
import { RouteCard } from './route-card';

const SETUPS: { value: AndroidSetup; label: string }[] = [
	{ value: 'stock', label: 'No' },
	{ value: 'xposed', label: 'Yes, with Vector' },
];
const QUESTION = 'Is your phone rooted?';

/**
 * Asks whether the phone is rooted, then shows how to install astral on it.
 * @returns The section.
 */
export function AndroidGuide() {
	const [setup, setSetup] = createSignal<AndroidSetup>('stock');

	return (
		<section class='guide' id='android' aria-labelledby='android-guide-heading'>
			<div class='section-head'>
				<h2 id='android-guide-heading'>Install on Android</h2>
				<p>One answer, then the steps and what Android’s errors mean.</p>
			</div>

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

			<RouteCard route={androidRoutes[setup()]} />
		</section>
	);
}
