import { For, Show, createSignal } from 'solid-js';

import type { CrawledScreen, ScrambledText } from '~/studio/phone-control';
import { type SmallTarget, touchTargets } from '~/studio/engine/preview';
import { setContrastNodes } from '~/studio/sim/contrast-outlines';
import { shownLayout } from '~/studio/sim/phone-layout';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

function groupedTargets(found: SmallTarget[]): string[] {
	const counts = new Map<string, number>();

	for (const target of found) {
		const line = `“${target.label}” ${Math.round(target.width)} × ${Math.round(target.height)}`;
		counts.set(line, (counts.get(line) ?? 0) + 1);
	}

	return [...counts].map(([line, count]) => (count > 1 ? `${line} ×${count}` : line));
}

function placeOf(source: string, { addon, offset }: ScrambledText): string {
	if (offset === null) return addon;

	const before = new TextDecoder().decode(new TextEncoder().encode(source).subarray(0, offset));

	return `${addon}, line ${before.split('\n').length}`;
}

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
				screen.contrast.length > 0 ||
				screen.scrambled.length > 0,
		);
	const faint = () => (screens() ?? []).filter((screen) => screen.contrast.length > 0).length;

	const mixed = () => (screens() ?? []).filter((screen) => screen.scrambled.length > 0).length;

	async function show(route: string) {
		await props.session.control.phone.happen({ kind: 'open', route });
		const failures = await props.session.control.contrast();
		setContrastNodes(new Set(failures.map((failure) => failure.node)));
	}
	const errored = () => (screens() ?? []).filter((screen) => screen.errors.length > 0).length;
	const [small, setSmall] = createSignal<SmallTarget[]>();
	const minimumTarget = () => (props.session.platform === 'android' ? 48 : 44);

	async function checkTargets() {
		const found = await Promise.all(
			shownLayout().map((layer) => touchTargets(layer.tree, layer.frames, minimumTarget())),
		);
		setSmall(found.flat());
	}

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
				<Button
					variant='secondary'
					size='sm'
					title='Lists buttons on the shown screen smaller than a finger needs'
					onClick={() => void checkTargets()}
				>
					Touch targets
				</Button>
			</div>
			<Show when={small()}>
				{(found) => (
					<div class={['tests-result', { failed: found().length > 0 }]}>
						<p class='console-muted'>
							{found().length === 0
								? `Every button on this screen is at least ${minimumTarget()} × ${minimumTarget()}`
								: `${found().length} buttons smaller than ${minimumTarget()} × ${minimumTarget()}`}
						</p>
						<Show when={found().length > 0}>
							<pre class='console-pre tests-error'>
								{groupedTargets(found()).join('\n')}
							</pre>
						</Show>
					</div>
				)}
			</Show>
			<Show when={screens()}>
				{(all) => (
					<p class='console-muted'>
						{all().filter((screen) => screen.opened).length} of {all().length} screens
						opened, {errored()} with errors, {faint()} with text below WCAG contrast,{' '}
						{mixed()} with text a right-to-left name scrambles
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
						<For each={screen.scrambled}>
							{(found) => (
								<div class='console-pre tests-error'>
									<p>
										{placeOf(props.session.source, found)}: “{found.text}” changes
										its order when the name runs from right to left. Wrap the
										name with <code>astral.text.isolate(name)</code>
									</p>
									<p>
										Shown as <bdi>{found.shown}</bdi>
									</p>
									<p>
										Meant as <bdi>{found.meant}</bdi>
									</p>
								</div>
							)}
						</For>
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
