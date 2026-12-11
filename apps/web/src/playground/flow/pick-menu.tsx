import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import { Button } from '~/ui';

import { categoryColor, flowPalette, type PaletteGroup, type PaletteItem } from './engine';

export type PickMenuProps = {
	x: number;
	y: number;
	group?: string | null;
	triggers?: boolean;
	pick: (item: PaletteItem) => void;
	close: () => void;
};

const STEP_MIME = 'application/x-astral-step';

function focus(element: HTMLElement) {
	queueMicrotask(() => element.focus());
}

/**
 * The menu that adds a step or trigger: a search over the palette, or a box for custom Lua.
 * @param props Where it opens, which category and kind it lists, and what to do with the pick.
 * @returns The menu.
 */
export function PickMenu(props: PickMenuProps) {
	const [query, setQuery] = createSignal('');
	const [custom, setCustom] = createSignal<string | null>(null);
	const groups = createMemo<PaletteGroup[]>(() => {
		const needle = query().trim().toLowerCase();
		const group = props.group ?? null;
		const triggers = props.triggers ?? false;

		return flowPalette()
			.filter((entry) => group === null || entry.name === group)
			.map((entry) => ({
				name: entry.name,
				items: entry.items.filter(
					(item) =>
						item.trigger === triggers &&
						`${item.title} ${item.description}`.toLowerCase().includes(needle),
				),
			}))
			.filter((entry) => entry.items.length > 0);
	});

	function choose(item: PaletteItem) {
		if (item.custom) {
			setCustom('');
		} else {
			props.pick(item);
		}
	}

	function addCustom() {
		const lua = custom();

		if (lua?.trim()) {
			props.pick({ title: 'Lua', description: '', lua, trigger: false, custom: true });
		}
	}

	onSettled(() => {
		function keydown(event: KeyboardEvent) {
			if (event.key === 'Escape') {
				props.close();
			}
		}

		addEventListener('keydown', keydown);

		return () => removeEventListener('keydown', keydown);
	});

	return (
		<>
			<div
				class='flow-menu-backdrop'
				role='presentation'
				onPointerDown={() => props.close()}
			/>
			<div
				class='flow-menu'
				role='dialog'
				aria-label={props.triggers ? 'Add a trigger' : 'Add a step'}
				style={{ left: `${props.x}px`, top: `${props.y}px` }}
			>
				<Show
					when={custom() === null}
					fallback={
						<>
							<textarea
								class='flow-code-area'
								placeholder='Write one or more Lua lines'
								value={custom() ?? ''}
								onInput={(event) => setCustom(event.currentTarget.value)}
								ref={focus}
							/>
							<div class='flow-actions'>
								<Button
									variant='secondary'
									size='sm'
									onClick={() => setCustom(null)}
								>
									Back
								</Button>
								<Button
									variant='primary'
									size='sm'
									disabled={!custom()?.trim()}
									onClick={addCustom}
								>
									Add
								</Button>
							</div>
						</>
					}
				>
					<input
						class='flow-search'
						type='search'
						placeholder={props.triggers ? 'Search triggers' : 'Search steps'}
						value={query()}
						onInput={(event) => setQuery(event.currentTarget.value)}
						ref={focus}
					/>
					<div class='flow-menu-list'>
						<For
							each={groups()}
							keyed={(entry) => entry.name}
							fallback={<p class='flow-note'>Nothing matches.</p>}
						>
							{(entry) => (
								<>
									<Show when={props.group === null || props.group === undefined}>
										<h4 style={{ color: categoryColor(entry().name) }}>
											{entry().name}
										</h4>
									</Show>
									<For
										each={entry().items}
										keyed={(item) => item.title + item.lua}
									>
										{(item) => (
											<button
												class='flow-menu-item'
												type='button'
												draggable='true'
												onDragStart={(event) =>
													event.dataTransfer?.setData(
														STEP_MIME,
														item().lua,
													)
												}
												onClick={() => choose(item())}
											>
												<span>{item().title}</span>
												<Show when={item().description}>
													<small>{item().description}</small>
												</Show>
											</button>
										)}
									</For>
								</>
							)}
						</For>
					</div>
				</Show>
			</div>
		</>
	);
}
