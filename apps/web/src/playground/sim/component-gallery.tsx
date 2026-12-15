import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import {
	screenComponents,
	type CapturedComponent,
	type PhoenixNode,
} from '~/playground/engine/preview';
import { nativeInsertLua } from '~/playground/engine/tools';

import { PROP_NAMES, startingValue } from './phoenix-props';
import { PropField } from './prop-field';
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

	const cuts = uniqueCuts();
	const lists = await Promise.all(cuts.map(({ name, cut }) => screenComponents(name, cut)));

	for (const [index, listed] of lists.entries()) {
		const { route } = cuts[index];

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

type Edits = Record<string, Record<string, unknown>>;

const WIRE_CACHE_PROPS = new Set(['viewMotion', 'worklet']);

function editedProps(component: Drawn, edits: Edits): Record<string, unknown> {
	return { ...component.props, ...edits[component.name] };
}

function editedNode(node: PhoenixNode, props: Record<string, unknown>): PhoenixNode {
	return {
		...node,
		props: Object.fromEntries(
			Object.entries(props).filter(([, value]) => value !== null),
		) as PhoenixNode['props'],
	};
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
	const [edits, setEdits] = createSignal<Edits>({});
	const [copied, setCopied] = createSignal(false);

	const setProp = (component: string, name: string, value: unknown) =>
		setEdits((current) => ({
			...current,
			[component]: { ...current[component], [name]: value },
		}));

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
										<PhoenixScreen
											node={editedNode(
												node(),
												editedProps(component(), edits()),
											)}
										/>
									</div>
								)}
							</Show>
							<div class='gallery-actions'>
								<select
									class='pg-input'
									aria-label='Add a property'
									value=''
									onChange={(event) => {
										const name = event.currentTarget.value;

										if (name)
											setProp(component().name, name, startingValue(name));
										event.currentTarget.value = '';
									}}
								>
									<option value=''>Add a property…</option>
									<For
										each={PROP_NAMES.filter(
											(name) =>
												editedProps(component(), edits())[name] ===
													undefined ||
												editedProps(component(), edits())[name] === null,
										)}
									>
										{(name) => <option value={name}>{name}</option>}
									</For>
								</select>
								<button
									type='button'
									class='pg-btn'
									onClick={() => {
										const props = Object.fromEntries(
											Object.entries(
												editedProps(component(), edits()),
											).filter(
												([name, value]) =>
													value !== null && !WIRE_CACHE_PROPS.has(name),
											),
										);
										void navigator.clipboard
											.writeText(nativeInsertLua(component().kind, props))
											.then(() => setCopied(true));
										setTimeout(() => setCopied(false), 1500);
									}}
								>
									{copied() ? 'Copied' : 'Copy as native insert'}
								</button>
								<button
									type='button'
									class='pg-btn'
									onClick={() =>
										setEdits((current) => ({
											...current,
											[component().name]: {},
										}))
									}
								>
									Reset
								</button>
							</div>
							<table class='gallery-props'>
								<tbody>
									<For
										each={Object.entries(
											editedProps(component(), edits()),
										).filter(([, value]) => value !== null)}
									>
										{(entry) => (
											<PropField
												name={entry[0]}
												value={entry[1]}
												onChange={(value) =>
													setProp(component().name, entry[0], value)
												}
												onRemove={() =>
													setProp(component().name, entry[0], null)
												}
											/>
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
