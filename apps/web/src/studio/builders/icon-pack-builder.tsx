import './builders.css';

import { For, Repeat, Show, createMemo, createSignal } from 'solid-js';

import { ICON_NAMES } from '~/studio/icon-names';
import { Icon } from '~/studio/sim/icon';
import { Button, Switch } from '~/ui';

import { pickFiles, readFile, type IconPack } from './icon-pack';
import { IconRecipePanel } from './icon-recipe-panel';
import { Details, RemoveButton, Section } from './parts';
import { matchIconName } from './icon-name';
import { edit } from './editable';

export type IconPackBuilderProps = { pack: IconPack };

type IconCellProps = {
	pack: IconPack;
	name: string;
	onPick: (files: File[], name: string) => void;
};

const SHOWN_ICONS = 120;
const KNOWN_ICONS: ReadonlySet<string> = new Set(ICON_NAMES);
const PNG = /\.png$/i;

function droppedPngs(event: DragEvent): File[] {
	return [...(event.dataTransfer?.files ?? [])].filter((file) => PNG.test(file.name));
}

/** One icon in the grid: click or drop a PNG to replace it, its button puts Discord's back. */
function IconCell(props: IconCellProps) {
	function entry() {
		return props.pack.icons[props.name];
	}

	function remove() {
		edit(props.pack, (pack) => {
			delete pack.icons[props.name];
		});
	}

	function drop(event: DragEvent) {
		event.preventDefault();
		event.stopPropagation();

		const file = droppedPngs(event)[0];

		if (file) {
			props.onPick([file], props.name);
		}
	}

	return (
		<div class='picture-cell'>
			<button
				class={['icon-cell', { replaced: Boolean(entry()) }]}
				type='button'
				title={`${props.name}: click to ${entry() ? 'replace' : 'add a PNG'}`}
				onClick={async () => props.onPick(await pickFiles('image/png', false), props.name)}
				onDragOver={(event) => event.preventDefault()}
				onDrop={drop}
			>
				<Icon name={entry()?.url ?? props.name} size={28} />
				<span class='icon-cell-name'>{props.name.replace(/^ic_(mana_)?/, '')}</span>
			</button>
			<Show when={entry()}>
				<RemoveButton label={`Put Discord's ${props.name} back`} onClick={remove} />
			</Show>
		</div>
	);
}

/**
 * The icon pack form: details, a searchable grid of Discord's icons to replace, and aliases.
 * @param props The icon pack, a store made by `editable`.
 * @returns The builder.
 */
export function IconPackBuilder(props: IconPackBuilderProps) {
	const [query, setQuery] = createSignal('');
	const [replacedOnly, setReplacedOnly] = createSignal(false);
	const [over, setOver] = createSignal(false);

	const names = createMemo(() => {
		const search = query().trim();
		const all = [...new Set([...ICON_NAMES, ...Object.keys(props.pack.icons)])];

		return all.filter(
			(name) => name.includes(search) && (!replacedOnly() || Boolean(props.pack.icons[name])),
		);
	});

	const unmatched = createMemo(() =>
		Object.keys(props.pack.icons).filter((name) => !KNOWN_ICONS.has(name)),
	);

	function replacedLine(): string {
		const known = Object.keys(props.pack.icons).length - unmatched().length;

		return `${known} of ${ICON_NAMES.length} replaced`;
	}

	async function addFiles(files: File[], forName?: string) {
		const named = files.flatMap((file) => {
			const name = forName ?? matchIconName(file.name, KNOWN_ICONS);

			return name ? [{ name, file }] : [];
		});
		const icons = await Promise.all(
			named.map(async ({ name, file }) => [name, await readFile(file, 'image/png')] as const),
		);

		edit(props.pack, (pack) => Object.assign(pack.icons, Object.fromEntries(icons)));
	}

	function dragOver(event: DragEvent) {
		event.preventDefault();
		setOver(true);
	}

	function drop(event: DragEvent) {
		event.preventDefault();
		setOver(false);
		void addFiles(droppedPngs(event));
	}

	return (
		<>
			<Details addon={props.pack} />
			<IconRecipePanel pack={props.pack} />
			<Section title='Icons' meta={replacedLine()} wide>
				<button
					class={['builder-drop', { over: over() }]}
					type='button'
					onClick={async () => addFiles(await pickFiles('image/png', true))}
					onDragOver={dragOver}
					onDragLeave={() => setOver(false)}
					onDrop={drop}
				>
					Drop PNGs here or click to choose
					<span class='builder-meta'>Named like ic_mana_bell@3x.png</span>
				</button>
				<Show when={unmatched().length > 0}>
					<p class='builder-meta builder-unmatched'>
						{unmatched().length} PNG{unmatched().length === 1 ? '' : 's'} matched no
						Discord icon: {unmatched().slice(0, 8).join(', ')}
						{unmatched().length > 8 ? '…' : ''}. Rename them, or use them in an alias
						below.
					</p>
				</Show>
				<div class='builder-filter'>
					<input
						class='builder-input'
						data-own-undo
						placeholder='Search icons'
						aria-label='Search icons'
						value={query()}
						onInput={(event) => setQuery(event.currentTarget.value)}
					/>
					<Switch
						label='Replaced only'
						checked={replacedOnly()}
						onCheckedChange={(on) => setReplacedOnly(on)}
					/>
				</div>
				<div class='icon-grid'>
					<For each={names().slice(0, SHOWN_ICONS)}>
						{(name) => (
							<IconCell
								pack={props.pack}
								name={name}
								onPick={(files, forName) => void addFiles(files, forName)}
							/>
						)}
					</For>
				</div>
				<Show when={names().length > SHOWN_ICONS}>
					<p class='builder-meta'>
						Showing {SHOWN_ICONS} of {names().length}. Search for the rest.
					</p>
				</Show>
			</Section>
			<Section title='Aliases' help='Draw one icon with another you replaced.' wide>
				<div class='builder-rows'>
					<Repeat count={props.pack.aliases.length}>
						{(index) => (
							<div class='builder-color-row'>
								<input
									class='builder-input'
									list='icon-name-list'
									placeholder='Icon'
									aria-label='Icon'
									value={props.pack.aliases[index].name}
									onChange={(event) =>
										edit(
											props.pack,
											(pack) =>
												(pack.aliases[index].name =
													event.currentTarget.value.trim()),
										)
									}
								/>
								<span class='builder-arrow'>→</span>
								<input
									class='builder-input'
									list='icon-name-list'
									placeholder='Drawn with'
									aria-label='Drawn with'
									value={props.pack.aliases[index].target}
									onChange={(event) =>
										edit(
											props.pack,
											(pack) =>
												(pack.aliases[index].target =
													event.currentTarget.value.trim()),
										)
									}
								/>
								<RemoveButton
									label='Remove alias'
									onClick={() =>
										edit(props.pack, (pack) => pack.aliases.splice(index, 1))
									}
								/>
							</div>
						)}
					</Repeat>
				</div>
				<Button
					class='builder-add'
					variant='secondary'
					size='sm'
					onClick={() =>
						edit(props.pack, (pack) => pack.aliases.push({ name: '', target: '' }))
					}
				>
					Add alias
				</Button>
				<datalist id='icon-name-list'>
					<For each={ICON_NAMES}>{(name) => <option value={name} />}</For>
				</datalist>
			</Section>
		</>
	);
}
