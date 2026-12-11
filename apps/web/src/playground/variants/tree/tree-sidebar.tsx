import '~/playground/workspace/workspace.css';
import './tree.css';

import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from '@ui-sdk/solid/menu';
import { For, Show, createSignal } from 'solid-js';

import { draftKind, importFiles, newPlugin } from '~/playground/variants/files';
import type { Collection } from '~/playground/workspace/collections';
import type { Workspace } from '~/playground/workspace/workspace';
import { RowMenu } from '~/playground/workspace/row-menu';
import { ChevronRightIcon, DotsIcon } from '~/ui/icons';
import { Account } from '~/playground/account';
import { Tooltip } from '~/ui';

type TreeProps = { workspace: Workspace };
type FolderProps = { workspace: Workspace; collection: Collection };

/** A plus, for the new-plugin button. */
function PlusIcon() {
	return (
		<svg
			viewBox='0 0 24 24'
			fill='none'
			stroke='currentColor'
			stroke-width='2'
			stroke-linecap='round'
			aria-hidden='true'
		>
			<path d='M12 5v14' />
			<path d='M5 12h14' />
		</svg>
	);
}

/**
 * A collection as a folder, and its plugins under it while it's expanded.
 * @param props The workspace and the collection.
 * @returns The tree item.
 */
function Folder(props: FolderProps) {
	const workspace = () => props.workspace;
	const id = () => props.collection.id;

	return (
		<li>
			<div class='tree-row tree-folder'>
				<button
					type='button'
					class='tree-button'
					aria-expanded={props.collection.expanded ? 'true' : 'false'}
					onClick={() => workspace().collections.toggle(id())}
				>
					<ChevronRightIcon class='tree-chevron' />
					<span class='tree-name'>{props.collection.name}</span>
				</button>
				<RowMenu
					label='Collection actions'
					actions={[
						{ label: 'New plugin', run: () => void workspace().newPlugin(id()) },
						{ label: 'Rename', run: () => void workspace().renameCollection(id()) },
						{ label: 'Export as zip', run: () => workspace().exportCollection(id()) },
						{
							label: 'Delete',
							run: () => void workspace().removeCollection(id()),
							danger: true,
						},
					]}
				/>
			</div>
			<Show when={props.collection.expanded}>
				<ul>
					<For
						each={props.collection.plugins}
						fallback={<li class='tree-empty'>Empty</li>}
					>
						{(plugin) => {
							const target = () => ({ collection: id(), plugin: plugin.id });
							const active = () => workspace().collections.open?.plugin === plugin.id;

							return (
								<li>
									<div class='tree-row' data-active={active() ? '' : undefined}>
										<button
											type='button'
											class='tree-button'
											aria-current={active() ? 'page' : undefined}
											onClick={() => workspace().openPlugin(target())}
										>
											<span class='tree-name'>{plugin.name}</span>
										</button>
										<RowMenu
											label='Plugin actions'
											actions={[
												{
													label: 'Rename',
													run: () =>
														void workspace().renamePlugin(target()),
												},
												{
													label: 'Duplicate',
													run: () =>
														workspace().duplicatePlugin(target()),
												},
												{
													label: 'Delete',
													run: () =>
														void workspace().removePlugin(target()),
													danger: true,
												},
											]}
										/>
									</div>
								</li>
							);
						}}
					</For>
				</ul>
			</Show>
		</li>
	);
}

/**
 * Variant 1: the plugins as one plain tree. The open file is the highlighted row; an example sits on top
 * until its first edit saves it into My plugins.
 * @param props The workspace it shows.
 * @returns The sidebar.
 */
export function TreeSidebar(props: TreeProps) {
	const [dropping, setDropping] = createSignal(false);
	const workspace = () => props.workspace;

	function drop(event: DragEvent) {
		event.preventDefault();
		setDropping(false);
		void workspace().importFiles([...(event.dataTransfer?.files ?? [])]);
	}

	function dragOver(event: DragEvent) {
		if (!event.dataTransfer?.types.includes('Files')) {
			return;
		}

		event.preventDefault();
		setDropping(true);
	}

	return (
		<section
			class='tree'
			data-dropping={dropping() ? '' : undefined}
			aria-label='Plugins'
			onDragOver={dragOver}
			onDragLeave={() => setDropping(false)}
			onDrop={drop}
		>
			<header class='tree-head'>
				<h2 class='tree-title'>Plugins</h2>
				<Tooltip
					label='New plugin'
					class='pg-icon-button tree-icon'
					aria-label='New plugin'
					onClick={() => newPlugin(workspace())}
				>
					<PlusIcon />
				</Tooltip>
				<Menu>
					<MenuTrigger class='pg-icon-button tree-icon' aria-label='More'>
						<DotsIcon />
					</MenuTrigger>
					<MenuContent class='ws-menu' side='bottom' align='end' sideOffset={4}>
						<MenuItem onSelect={() => importFiles(workspace())}>
							Import .zip or .lua…
						</MenuItem>
						<MenuItem onSelect={() => void workspace().newCollection()}>
							New collection…
						</MenuItem>
						<MenuSeparator />
						<MenuItem onSelect={() => workspace().toggleSidebar()}>
							Hide sidebar
						</MenuItem>
					</MenuContent>
				</Menu>
			</header>
			<ul class='tree-list'>
				<Show when={!workspace().collections.open}>
					<li>
						<div class='tree-row' data-active=''>
							<span class='tree-button' aria-current='page'>
								<span class='tree-name'>{workspace().title}</span>
								<span class='tree-tag'>{draftKind(workspace()).toLowerCase()}</span>
							</span>
						</div>
					</li>
				</Show>
				<For each={workspace().collections.collections}>
					{(collection) => <Folder workspace={workspace()} collection={collection} />}
				</For>
			</ul>
			<footer class='tree-foot'>
				<Account workspace={workspace()} place='tree' />
			</footer>
		</section>
	);
}
