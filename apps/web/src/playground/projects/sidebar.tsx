import './sidebar.css';

import { Menu, MenuContent, MenuContextTrigger, MenuTrigger } from '@ui-sdk/solid/menu';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';

import { Account } from '~/playground/account';
import { ActionList, createHint, type Action } from '~/playground/commands';
import { KEYS } from '~/playground/keys';
import { kindOf, type Project, type SavedAddon } from '~/playground/workspace/projects';
import { Tooltip } from '~/ui';
import { ChevronRightIcon, DotsIcon, PlusIcon, SidebarIcon } from '~/ui/icons';

import {
	addonActions,
	draftKind,
	newAddonActions,
	projectActions,
	startActions,
	type ProjectHost,
} from './actions';
import { KindIcon } from './kind-icon';
import { kindEntry } from './kinds';

const DRAGGED = 'application/x-astral-addon';

type SidebarProps = { host: ProjectHost };
type FolderProps = { host: ProjectHost; project: Project };
type AddonRowProps = { host: ProjectHost; project: Project; addon: SavedAddon };
type RowProps = {
	label: string;
	actions: () => Action[];
	active?: boolean;
	folder?: boolean;
	/** The addon this row drags, as `project:addon`. */
	dragged?: string;
	drop: (dragged: string) => void;
	children: JSX.Element;
};

/** A row of the tree: its `⋯` menu also opens on a right-click, and addons can be dropped on it. */
function Row(props: RowProps) {
	const [over, setOver] = createSignal(false);

	function dragOver(event: DragEvent) {
		if (event.dataTransfer?.types.includes(DRAGGED)) {
			event.preventDefault();
			event.stopPropagation();
			setOver(true);
		}
	}

	function drop(event: DragEvent) {
		const dragged = event.dataTransfer?.getData(DRAGGED);

		setOver(false);

		if (dragged) {
			event.preventDefault();
			event.stopPropagation();
			props.drop(dragged);
		}
	}

	return (
		<Menu>
			<MenuContextTrigger
				class={['tree-row', { 'tree-folder': props.folder }]}
				data-active={props.active ? '' : undefined}
				data-over={over() ? '' : undefined}
				draggable={props.dragged ? 'true' : undefined}
				onDragStart={(event: DragEvent) =>
					props.dragged && event.dataTransfer?.setData(DRAGGED, props.dragged)
				}
				onDragOver={dragOver}
				onDragLeave={() => setOver(false)}
				onDrop={drop}
			>
				{props.children}
				<MenuTrigger class='ws-row-menu' aria-label={`${props.label} actions`}>
					<DotsIcon />
				</MenuTrigger>
			</MenuContextTrigger>
			<MenuContent class='pg-actions' side='bottom' align='end' sideOffset={4}>
				<ActionList actions={props.actions()} />
			</MenuContent>
		</Menu>
	);
}

/** An addon under its project: its kind's icon and its name. */
function AddonRow(props: AddonRowProps) {
	const workspace = () => props.host.workspace;
	const target = () => ({ project: props.project.id, addon: props.addon.id });
	const active = () => workspace().projects.open?.addon === props.addon.id;
	const kind = () => kindEntry(kindOf(props.addon));
	const worn = () => workspace().projects.worn[kind().kind] === props.addon.id;

	return (
		<li>
			<Row
				label={props.addon.name}
				active={active()}
				actions={() => addonActions(props.host, target())}
				dragged={`${props.project.id}:${props.addon.id}`}
				drop={(dragged) => moveTo(props.host, dragged, props.project.id, props.addon.id)}
			>
				<button
					type='button'
					class='tree-button'
					title={kind().label}
					aria-current={active() ? 'page' : undefined}
					onClick={() => void workspace().openAddon(target())}
				>
					<KindIcon kind={kind().kind} class='tree-kind' />
					<span class='tree-name'>{props.addon.name}</span>
					<Show when={worn()}>
						<span class='tree-tag'>on phone</span>
					</Show>
				</button>
			</Row>
		</li>
	);
}

function moveTo(host: ProjectHost, dragged: string, project: string, before?: string) {
	const [from, addon] = dragged.split(':');

	host.workspace.projects.moveAddon({ project: from, addon }, project, before);
}

/** A project as a folder, and its addons under it while it's expanded. */
function Folder(props: FolderProps) {
	const projects = () => props.host.workspace.projects;
	const id = () => props.project.id;

	return (
		<li>
			<Row
				label={props.project.name}
				folder
				actions={() => projectActions(props.host.workspace, id())}
				drop={(dragged) => moveTo(props.host, dragged, id())}
			>
				<button
					type='button'
					class='tree-button'
					aria-expanded={props.project.expanded ? 'true' : 'false'}
					onClick={() => projects().toggle(id())}
				>
					<ChevronRightIcon class='tree-chevron' />
					<span class='tree-name'>{props.project.name}</span>
				</button>
			</Row>
			<Show when={props.project.expanded}>
				<ul>
					<For
						each={props.project.addons}
						fallback={
							<li>
								<button
									type='button'
									class='tree-button tree-add'
									onClick={() =>
										(props.host.workspace.creating = { project: id() })
									}
								>
									<PlusIcon class='tree-kind' />
									<span class='tree-name'>New addon</span>
								</button>
							</li>
						}
					>
						{(addon) => (
							<AddonRow host={props.host} project={props.project} addon={addon} />
						)}
					</For>
				</ul>
			</Show>
		</li>
	);
}

/**
 * The projects as one tree, each holding any mix of plugins, themes and packs. The open addon is the
 * highlighted row; an addon in no project yet sits on top until its first edit saves it.
 * @param props The workspace and the dialogs its menus open.
 * @returns The sidebar.
 */
export function ProjectSidebar(props: SidebarProps) {
	const [dropping, setDropping] = createSignal(false);
	const hint = createHint();
	const workspace = () => props.host.workspace;

	function drop(event: DragEvent) {
		event.preventDefault();
		setDropping(false);
		void workspace().importFiles([...(event.dataTransfer?.files ?? [])]);
	}

	function dragOver(event: DragEvent) {
		if (event.dataTransfer?.types.includes('Files')) {
			event.preventDefault();
			setDropping(true);
		}
	}

	return (
		<section
			class='tree'
			data-dropping={dropping() ? '' : undefined}
			aria-label='Projects'
			onDragOver={dragOver}
			onDragLeave={() => setDropping(false)}
			onDrop={drop}
		>
			<header class='tree-head'>
				<h2 class='tree-title'>Projects</h2>
				<Menu>
					<MenuTrigger class='pg-icon-button tree-icon' aria-label='New'>
						<PlusIcon />
					</MenuTrigger>
					<MenuContent class='pg-actions' side='bottom' align='end' sideOffset={4}>
						<ActionList
							actions={[
								...newAddonActions(workspace()),
								...startActions(workspace())
									.filter((action) => action.id !== 'new-addon')
									.map((action) => ({ ...action, group: 'Project' })),
							]}
						/>
					</MenuContent>
				</Menu>
				<Tooltip
					label={hint('Hide projects', KEYS.sidebar)}
					class='pg-icon-button tree-icon'
					aria-label='Hide projects'
					onClick={() => workspace().toggleSidebar()}
				>
					<SidebarIcon />
				</Tooltip>
			</header>
			<ul class='tree-list'>
				<Show when={!workspace().projects.open}>
					<li>
						<Row
							label={workspace().title}
							active
							actions={() => addonActions(props.host, null)}
							drop={() => undefined}
						>
							<span class='tree-button tree-draft' aria-current='page'>
								<KindIcon kind={props.host.studio.mode} class='tree-kind' />
								<span class='tree-name'>{workspace().title}</span>
								<span class='tree-tag'>{draftKind(workspace()).toLowerCase()}</span>
							</span>
						</Row>
					</li>
				</Show>
				<For each={workspace().projects.projects}>
					{(project) => <Folder host={props.host} project={project} />}
				</For>
			</ul>
			<footer class='tree-foot'>
				<Account workspace={workspace()} place='tree' />
			</footer>
		</section>
	);
}
