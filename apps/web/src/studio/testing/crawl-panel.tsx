import { For, Show, createSignal } from 'solid-js';

import type { CrawledScreen } from '~/studio/phone-control';
import { setContrastNodes } from '~/studio/sim/contrast-outlines';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

/**
 * Opens every screen with the addon running and lists the ones that failed to open, logged errors or reached
 * something the simulator does not cover.
 * @param props The session whose phone is crawled.
 * @returns The panel.
 */
export function CrawlPanel(props: { session: Session }) {
	const [screens, setScreens] = createSignal<CrawledScreen[]>();
	const [crawling, setCrawling] = createSignal(false);
	const noted = () =>
		(screens() ?? []).filter(
			(screen) =>
				!screen.opened ||
				screen.errors.length > 0 ||
				screen.unsimulated.length > 0 ||
				screen.contrast.length > 0,
		);
	const faint = () => (screens() ?? []).filter((screen) => screen.contrast.length > 0).length;

	async function show(route: string) {
		await props.session.control.phone.happen({ kind: 'open', route });
		const failures = await props.session.control.contrast();
		setContrastNodes(new Set(failures.map((failure) => failure.node)));
	}
	const errored = () => (screens() ?? []).filter((screen) => screen.errors.length > 0).length;

	async function crawl() {
		setCrawling(true);
		setContrastNodes(new Set<number>());

		try {
			setScreens((await props.session.control.crawl()).screens);
		} finally {
			setCrawling(false);
		}
	}

	return (
		<div class='tests-crawl'>
			<div class='tests-head'>
				<span>Every screen</span>
				<Button
					variant='secondary'
					size='sm'
					disabled={crawling() || !props.session.control.phone.on}
					onClick={() => void crawl()}
				>
					{crawling() ? 'Crawling…' : 'Crawl screens'}
				</Button>
			</div>
			<Show when={screens()}>
				{(all) => (
					<p class='console-muted'>
						{all().filter((screen) => screen.opened).length} of {all().length} screens
						opened, {errored()} with errors, {faint()} with text below WCAG contrast
					</p>
				)}
			</Show>
			<For each={noted()}>
				{(screen) => (
					<div class={['tests-result', { failed: screen.errors.length > 0 }]}>
						<div class='console-row'>
							<button
								type='button'
								class='crawl-route'
								onClick={() => void show(screen.route)}
							>
								{screen.route}
							</button>
							<Show when={!screen.opened}>
								<span class='console-muted'>did not open</span>
							</Show>
						</div>
						<Show when={screen.errors.length > 0}>
							<pre class='console-pre tests-error'>{screen.errors.join('\n')}</pre>
						</Show>
						<Show when={screen.contrast.length > 0}>
							<pre class='console-pre tests-error'>
								{screen.contrast
									.map(
										(failure) =>
											`“${failure.text}” ${failure.foreground} on ${failure.background}: ${failure.ratio}:1, needs ${failure.needed}:1`,
									)
									.join('\n')}
							</pre>
						</Show>
						<Show when={screen.unsimulated.length > 0}>
							<pre class='console-pre'>
								Not simulated: {screen.unsimulated.join(', ')}
							</pre>
						</Show>
					</div>
				)}
			</For>
		</div>
	);
}
