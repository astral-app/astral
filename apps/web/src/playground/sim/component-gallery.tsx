import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import { screenComponents, type CapturedComponent } from '~/playground/engine/preview';

import { PhoenixScreen } from './phoenix-view';
import { REAL_CUTS } from './screen-cuts';

type Drawn = CapturedComponent & { route: string };

function uniqueCuts() {
	const seen = new Map<string, { route: string; name: string; cut: number }>();

	for (const [route, real] of Object.entries(REAL_CUTS)) {
		const key = `${real.name}:${real.cut}`;

		if (!seen.has(key)) {
			seen.set(key, { route, ...real });
		}
	}

	return [...seen.values()];
}

async function gather(): Promise<Drawn[]> {
	const found = new Map<string, Drawn>();

	for (const { route, name, cut } of uniqueCuts()) {
		const listed = await screenComponents(name, cut);

		for (const component of listed) {
			const known = found.get(component.name);

			if (!known) {
				found.set(component.name, { ...component, route });
			} else if (component.uses > known.uses) {
				known.uses = component.uses;
			}
		}
	}

	return [...found.values()].sort((left, right) => left.name.localeCompare(right.name));
}

function shownValue(value: unknown): string {
	return typeof value === 'string' ? value : JSON.stringify(value);
}

/**
 * Every named Discord component the captured screens draw, with its real props and a live example.
 * @returns The gallery.
 */
export function ComponentGallery() {
	const [components, setComponents] = createSignal<Drawn[] | null>(null);
	const [failure, setFailure] = createSignal<string | null>(null);
	const [query, setQuery] = createSignal('');
	const [picked, setPicked] = createSignal<string | null>(null);

	const matching = createMemo(() => {
		const needle = query().trim().toLowerCase();

		return (components() ?? []).filter(
			(component) => !needle || component.name.toLowerCase().includes(needle),
		);
	});

	onSettled(() => {
		gather()
			.then(setComponents)
			.catch((error: Error) => setFailure(error.message));
	});

	const selected = createMemo(
		() => matching().find((component) => component.name === picked()) ?? matching()[0],
	);

	return (
		<div class='gallery'>
			<Show when={!failure()} fallback={<p class='console-muted'>{failure()}</p>}>
				<div class='gallery-list'>
					<input
						class='pg-input'
						type='search'
						placeholder='Filter components'
						aria-label='Filter components'
						value={query()}
						onInput={(event) => setQuery(event.currentTarget.value)}
					/>
					<Show
						when={components()}
						fallback={<p class='console-muted'>Reading the captured screens…</p>}
					>
						<p class='console-muted'>{matching().length} components</p>
						<ul>
							<For each={matching()}>
								{(component) => (
									<li>
										<button
											type='button'
											class='gallery-item'
											aria-pressed={
												selected()?.name === component.name
													? 'true'
													: 'false'
											}
											onClick={() => setPicked(component.name)}
										>
											<span>{component.name}</span>
											<span class='gallery-meta'>
												{component.route} · {component.uses}×
											</span>
										</button>
									</li>
								)}
							</For>
						</ul>
					</Show>
				</div>
				<Show when={selected()}>
					{(component) => (
						<div class='gallery-detail'>
							<h3>{component().name}</h3>
							<p class='console-muted'>
								{component().kind} · {component().nodes} nodes · seen on{' '}
								{component().route}
							</p>
							<Show
								when={component().node}
								fallback={
									<p class='console-muted'>Too large to draw on its own.</p>
								}
							>
								{(node) => (
									<div class='gallery-stage'>
										<PhoenixScreen node={node()} />
									</div>
								)}
							</Show>
							<table class='gallery-props'>
								<tbody>
									<For each={Object.entries(component().props)}>
										{(entry) => (
											<tr>
												<th>{entry[0]}</th>
												<td>{shownValue(entry[1])}</td>
											</tr>
										)}
									</For>
								</tbody>
							</table>
						</div>
					)}
				</Show>
			</Show>
		</div>
	);
}
