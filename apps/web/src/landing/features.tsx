import './feature-art.css';
import './feature-art-more.css';
import './features.css';

import { createSignal, For } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { CoreArt, SandboxArt, SpeedArt, ThemeArt } from './feature-art';

// Milliseconds astral adds to Discord's launch. Not measured yet: a placeholder.
const launchTime = 12;

type Feature = { art: () => JSX.Element; title: string; body: string };

const features: Feature[] = [
	{
		art: () => <SpeedArt launch={launchTime} />,
		title: 'Just as fast',
		body: 'Discord stays as smooth as ever.',
	},
	{
		art: SandboxArt,
		title: "Plugins can't crash Discord",
		body: 'If a plugin breaks, astral turns it off.',
	},
	{
		art: ThemeArt,
		title: 'Make it yours',
		body: 'Colours, icons, emoji, fonts and plugins.',
	},
	{
		art: CoreArt,
		title: 'iPhone and Android',
		body: 'No jailbreak or root needed.',
	},
];

// One large stage and a list beside it. Each item's progress bar runs out, then the next one takes the stage.
function Spotlight() {
	const [active, setActive] = createSignal(0);

	return (
		<div class='spot'>
			<div class='spot-list' role='tablist' aria-label='Features'>
				<For each={features}>
					{(feature, i) => (
						<button
							type='button'
							role='tab'
							class='spot-item'
							aria-selected={active() === i() ? 'true' : 'false'}
							onClick={() => setActive(i())}
						>
							<h3>{feature.title}</h3>
							{/* Every body sits stacked in each item, only its own visible, so all items open to the tallest
							    body's height and a switch trades the same height in and out: the page never shifts. */}
							<div class='spot-more'>
								<div class='spot-more-inner'>
									<div class='spot-bodies'>
										<For each={features}>
											{(other, j) => (
												<p
													class={{ 'spot-ghost': j() !== i() }}
													aria-hidden={j() !== i() ? 'true' : undefined}
												>
													{other.body}
												</p>
											)}
										</For>
									</div>
									<span
										class='spot-progress'
										onAnimationEnd={() =>
											setActive((i() + 1) % features.length)
										}
									/>
								</div>
							</div>
						</button>
					)}
				</For>
			</div>
			<div class='spot-stage'>
				<For each={features}>
					{(feature, i) => (
						<div
							class={{
								'feature-art': true,
								'spot-scene': true,
								active: active() === i(),
							}}
							aria-hidden='true'
						>
							{feature.art()}
						</div>
					)}
				</For>
			</div>
		</div>
	);
}

/**
 * The "Why astral" section: each feature in a list beside a stage that plays its illustration.
 * @returns The section.
 */
export function Features() {
	return (
		<section class='features' aria-labelledby='features-title'>
			<div class='wrap section-head'>
				<p class='eyebrow'>Why astral</p>
				<h2 id='features-title'>Discord, the way you like it</h2>
			</div>
			<div class='wrap'>
				<Spotlight />
			</div>
		</section>
	);
}
