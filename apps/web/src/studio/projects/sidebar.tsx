import './sidebar.css';

import { Menu, MenuContent, MenuContextTrigger, MenuTrigger } from '@ui-sdk/solid/menu';
import type { JSX } from '@solidjs/web';
import { For, Show, createSignal } from 'solid-js';

import { Account } from '~/studio/account';
import { ActionList, createHint, type Action } from '~/studio/commands';
import { KEYS } from '~/studio/keys';
import { kindOf, type Project, type SavedAddon } from '~/studio/workspace/projects';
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
import {
	DRAFT_DRAG,
	addonDrag,
	createDropTarget,
	entryBehind,
	placeAddon,
	startDrag,
	type Drag,
	type Place,
} from './tree-drag';

type SidebarProps = { host: ProjectHost };
type FolderProps = { host: ProjectHost; project: Project };
type AddonRowProps = { host: ProjectHost; project: Project; addon: SavedAddon };
type RowProps = {
	label: string;
	actions: () => Action[];
	active?: boolean;
	folder?: boolean;
	drag?: Drag;
	over?: Place;
	children: JSX.Element;
};

function Row(props: RowProps) {
	return (
		<Menu>
			<MenuContextTrigger
				class={['tree-row', { 'tree-folder': props.folder }]}
				data-active={props.active ? '' : undefined}
				data-over={props.over}
				draggable={props.drag ? 'true' : undefined}
				onDragStart={(event: DragEvent) => props.drag && startDrag(event, props.drag)}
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

function AddonRow(props: AddonRowProps) {
	const workspace = () => props.host.workspace;
	const target = () => ({ project: props.project.id, addon: props.addon.id });
	const active = () => workspace().projects.open?.addon === props.addon.id;
	const kind = () => kindEntry(kindOf(props.addon));
	const worn = () => workspace().projects.isWorn(props.addon);
	const landing = createDropTarget({
		accepts: { addon: 'beside' },
		drop: ({ value }, place) => {
			const ids = props.project.addons.map(({ id }) => id);

			placeAddon(
				workspace(),
				value,
				props.project.id,
				entryBehind(ids, props.addon.id, place),
			);
		},
	});

	return (
		<li
			onDragOver={landing.onDragOver}
			onDragLeave={landing.onDragLeave}
			onDrop={landing.onDrop}
		>
			<Row
				label={props.addon.name}
				active={active()}
				actions={() => addonActions(props.host, target())}
				drag={addonDrag(props.project.id, props.addon.id)}
				over={landing.over()}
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

function Folder(props: FolderProps) {
	const projects = () => props.host.workspace.projects;
	const id = () => props.project.id;
	const landing = createDropTarget({
		accepts: { addon: 'into', project: 'beside' },
		drop: ({ kind, value }, place) => {
			if (kind === 'addon') {
				placeAddon(props.host.workspace, value, id());
			} else {
				const ids = projects().projects.map((project) => project.id);

				projects().moveProject(value, entryBehind(ids, id(), place));
			}
		},
	});

	return (
		<li
			class='tree-project'
			data-over={landing.over()}
			onDragOver={landing.onDragOver}
			onDragLeave={landing.onDragLeave}
			onDrop={landing.onDrop}
		>
			<Row
				label={props.project.name}
				folder
				actions={() => projectActions(props.host.workspace, id())}
				drag={{ kind: 'project', value: id() }}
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
		if (event.defaultPrevented) {
			return;
		}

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
							drag={DRAFT_DRAG}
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
