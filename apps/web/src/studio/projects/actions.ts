import type { Action } from '~/studio/commands';
import { KEYS } from '~/studio/keys';
import { examples } from '~/studio/examples';
import { lessons, lessonStart } from '~/studio/lessons/lessons';
import type { Studio } from '~/studio/studio';
import { kindOf, type OpenAddon } from '~/studio/workspace/projects';
import { canOpenFolders } from '~/studio/workspace/own-folder';
import type { Workspace } from '~/studio/workspace/workspace';
import {
	ClockIcon,
	CopyIcon,
	DownloadIcon,
	ExternalIcon,
	FolderIcon,
	LinkIcon,
	PencilIcon,
	PhoneIcon,
	PlusIcon,
	RefreshIcon,
	SlidersIcon,
	TrashIcon,
} from '~/ui/icons';

import { KINDS } from './kinds';

export type ProjectHost = {
	workspace: Workspace;
	studio: Studio;
	showDetails: () => void;
	showHistory: () => void;
	showPublish: () => void;
	showSync: () => void;
};

const PACKS_HOLD_FILES = "A pack's images and fonts don't fit in this.";
const BUNDLES_HOLD_PARTS = 'This syncs one file, and a bundle has many. Publish it instead.';

/**
 * Opens the file picker and imports what's picked.
 * @param workspace The workspace.
 * @param project The project single addons join, the open or first one by default.
 */
export function importFiles(workspace: Workspace, project?: string) {
	const input = document.createElement('input');

	input.type = 'file';
	input.accept = '.zip,.lua,.toml';
	input.multiple = true;
	input.addEventListener(
		'change',
		() => void workspace.importFiles([...(input.files ?? [])], project),
	);
	input.click();
}

/**
 * What the addon in no project is.
 * @param workspace The workspace.
 * @returns `Example` for an example, `Draft` for a shared or deleted addon.
 */
export function draftKind(workspace: Workspace): string {
	return (workspace.draft ?? '') in examples ? 'Example' : 'Draft';
}

/**
 * One entry per kind of addon, each opening the New addon dialog on it.
 * @param workspace The workspace.
 * @param project The project to add to, the open or first one by default.
 * @returns The actions.
 */
export function newAddonActions(workspace: Workspace, project?: string): Action[] {
	return KINDS.map(({ kind, label, icon }) => ({
		id: `new-${kind}`,
		label: `${label}…`,
		group: 'New',
		icon,
		run: () => (workspace.creating = { kind, project }),
	}));
}

/**
 * What starts something new: an addon of any kind, a project, or an import.
 * @param workspace The workspace.
 * @returns The actions.
 */
export function startActions(workspace: Workspace): Action[] {
	return [
		{
			id: 'new-addon',
			label: 'New addon…',
			group: 'New',
			icon: PlusIcon,
			run: () => (workspace.creating = {}),
		},
		{
			id: 'start-lesson',
			label: 'Start a lesson…',
			group: 'New',
			icon: PlusIcon,
			run: () => (workspace.creating = { kind: 'plugin', start: lessonStart(lessons[0].id) }),
		},
		{
			id: 'new-project',
			label: 'New project…',
			group: 'New',
			icon: FolderIcon,
			run: () => void workspace.newProject(),
		},
		{
			id: 'import',
			label: 'Import…',
			group: 'New',
			icon: DownloadIcon,
			run: () => importFiles(workspace),
		},
		workspace.folder.name === undefined
			? {
					id: 'follow-folder',
					label: 'Use your own editor…',
					group: 'New',
					icon: FolderIcon,
					unavailable: canOpenFolders()
						? undefined
						: "This browser can't open a folder. Chrome and Edge on a computer can.",
					run: () => void workspace.followFolder(),
				}
			: {
					id: 'leave-folder',
					label: `Stop following ${workspace.folder.name}`,
					group: 'New',
					icon: FolderIcon,
					run: () => workspace.folder.stop(),
				},
	];
}

/**
 * Everything a project can do, the same wherever its menu opens.
 * @param workspace The workspace.
 * @param id The project's id.
 * @returns The actions.
 */
export function projectActions(workspace: Workspace, id: string): Action[] {
	const group = 'Project';

	return [
		{
			id: 'project-new',
			label: 'New addon',
			group,
			icon: PlusIcon,
			choices: newAddonActions(workspace, id),
			run: () => undefined,
		},
		{
			id: 'project-import',
			label: 'Import into it…',
			group,
			icon: DownloadIcon,
			run: () => importFiles(workspace, id),
		},
		{
			id: 'project-rename',
			label: 'Rename…',
			group,
			icon: PencilIcon,
			run: () => void workspace.renameProject(id),
		},
		{
			id: 'project-export',
			label: 'Export project',
			group,
			icon: ExternalIcon,
			run: () => void workspace.exportProject(id),
		},
		{
			id: 'project-delete',
			label: 'Delete project…',
			group: 'Delete',
			icon: TrashIcon,
			danger: true,
			run: () => void workspace.removeProject(id),
		},
	];
}

function moveChoices(workspace: Workspace, open: OpenAddon): Action[] {
	return workspace.projects.projects
		.filter((project) => project.id !== open.project)
		.map((project) => ({
			id: `move-${project.id}`,
			label: project.name,
			group: 'Addon',
			icon: FolderIcon,
			run: () => workspace.projects.moveAddon(open, project.id),
		}));
}

function wornAction(host: ProjectHost, open: OpenAddon): Action {
	const { workspace } = host;
	const addon = workspace.projects.find(open);
	const kind = addon ? kindOf(addon) : 'plugin';
	const worn = addon !== undefined && workspace.projects.isWorn(addon);

	return {
		id: 'worn',
		label: worn ? 'Take off the phone' : 'Keep on the phone',
		group: 'Addon',
		icon: PhoneIcon,
		unavailable: kind === 'plugin' ? 'A plugin runs on the phone while it is open.' : undefined,
		run: () => void workspace.toggleWorn(open),
	};
}

/**
 * Everything an addon can do, the same for every kind and wherever its menu opens.
 * @param host The workspace, studio and dialogs.
 * @param open Where the addon lives, or null for one that's in no project yet.
 * @returns The actions, with what a kind can't do greyed out.
 */
export function addonActions(host: ProjectHost, open: OpenAddon | null): Action[] {
	const { workspace, studio } = host;
	const saved = open ? workspace.projects.find(open) : undefined;
	const kind = saved ? kindOf(saved) : studio.mode;
	const textOnly = kind.endsWith('-pack') || kind === 'shader' ? PACKS_HOLD_FILES : undefined;
	const oneFile = kind === 'bundle' ? BUNDLES_HOLD_PARTS : textOnly;
	const group = 'Addon';
	const opened = (then: () => void) => () => {
		if (open) {
			void workspace.openAddon(open).then(then);
		} else {
			then();
		}
	};
	const own: Action[] = open
		? [
				{
					id: 'rename',
					label: 'Rename…',
					group,
					icon: PencilIcon,
					run: () => void workspace.renameAddon(open),
				},
				{
					id: 'duplicate',
					label: 'Duplicate',
					group,
					icon: CopyIcon,
					run: () => void workspace.duplicateAddon(open),
				},
				{
					id: 'move',
					label: 'Move to',
					group,
					icon: FolderIcon,
					choices: moveChoices(workspace, open),
					unavailable:
						workspace.projects.projects.length > 1
							? undefined
							: 'There is no other project.',
					run: () => undefined,
				},
				wornAction(host, open),
			]
		: [
				{
					id: 'save-draft',
					label: 'Save to a project',
					group,
					icon: FolderIcon,
					run: () => workspace.saveDraft(workspace.title),
				},
			];

	return [
		{
			id: 'details',
			label: 'Details…',
			group,
			icon: SlidersIcon,
			keys: KEYS.project,
			run: opened(host.showDetails),
		},
		...own,
		{
			id: 'history',
			label: 'Version history…',
			group,
			icon: ClockIcon,
			unavailable: open ? textOnly : 'Save it to a project first.',
			run: opened(host.showHistory),
		},
		{
			id: 'export',
			label: 'Export',
			group: 'Share',
			icon: DownloadIcon,
			run: () => void workspace.exportAddon(open),
		},
		{
			id: 'share',
			label: 'Copy share link',
			group: 'Share',
			icon: LinkIcon,
			run: () => void workspace.shareAddon(open),
		},
		{
			id: 'publish',
			label: 'Publish to GitHub…',
			group: 'Share',
			icon: ExternalIcon,
			run: opened(host.showPublish),
		},
		{
			id: 'github-sync',
			label: 'Sync with GitHub…',
			group: 'Share',
			icon: RefreshIcon,
			unavailable: open ? oneFile : 'Save it to a project first.',
			run: opened(host.showSync),
		},
		...(open
			? [
					{
						id: 'delete',
						label: 'Delete…',
						group: 'Delete',
						icon: TrashIcon,
						danger: true,
						run: () => void workspace.removeAddon(open),
					},
				]
			: []),
	];
}
