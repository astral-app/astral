import { createSignal } from 'solid-js';

import type { Workspace } from '~/studio/workspace/workspace';

const TYPES = {
	addon: 'application/x-astral-addon',
	project: 'application/x-astral-project',
} as const;
const DRAFT = 'draft';

export type DragKind = keyof typeof TYPES;
export type Drag = { kind: DragKind; value: string };
/** Where something lands: inside the target, or right before or after it. */
export type Place = 'into' | 'before' | 'after';
/** How a target takes each kind that can be dropped on it: inside, or beside it. */
export type Accepts = Partial<Record<DragKind, 'into' | 'beside'>>;
type TargetOptions = { accepts: Accepts; drop: (drag: Drag, place: Place) => void };

/** The addon in the editor that is in no project yet. */
export const DRAFT_DRAG: Drag = { kind: 'addon', value: DRAFT };

/**
 * @param project The id of the project the addon is in.
 * @param addon Its id.
 * @returns What a drag of the addon carries.
 */
export function addonDrag(project: string, addon: string): Drag {
	return { kind: 'addon', value: `${project}:${addon}` };
}

/**
 * The entry something dropped beside another one goes in front of.
 * @param ids The entries in order.
 * @param target The entry it was dropped beside.
 * @param place The side.
 * @returns The id, or nothing for the end.
 */
export function entryBehind(ids: string[], target: string, place: Place): string | undefined {
	return place === 'before' ? target : ids[ids.indexOf(target) + 1];
}

/**
 * Puts a dragged addon into a project, saving it there first when it was in none.
 * @param workspace The workspace.
 * @param value What the drag carried.
 * @param project The project's id.
 * @param before The id of the addon it goes in front of, the end by default.
 */
export function placeAddon(workspace: Workspace, value: string, project: string, before?: string) {
	const { projects } = workspace;

	if (value === DRAFT) {
		if (projects.open) {
			return;
		}

		workspace.saveDraft(workspace.title, project);
	}

	const [from, addon] = value.split(':');
	const moved = value === DRAFT ? projects.open : { project: from, addon };

	if (moved && (value !== DRAFT || before)) {
		projects.moveAddon(moved, project, before);
	}
}

/**
 * Starts a drag from a row of the tree.
 * @param event The browser's event.
 * @param drag What is dragged.
 */
export function startDrag(event: DragEvent, drag: Drag) {
	event.dataTransfer?.setData(TYPES[drag.kind], drag.value);

	if (event.dataTransfer) {
		event.dataTransfer.effectAllowed = 'move';
	}
}

/**
 * Makes an element of the tree take drags.
 * @param options What it takes and what happens on a drop.
 * @returns Where the drag over it would land, and the handlers for the element.
 */
export function createDropTarget(options: TargetOptions) {
	const [over, setOver] = createSignal<Place | undefined>();

	function kindIn(event: DragEvent): DragKind | undefined {
		return (Object.keys(options.accepts) as DragKind[]).find((kind) =>
			event.dataTransfer?.types.includes(TYPES[kind]),
		);
	}

	function placeOf(event: DragEvent, kind: DragKind): Place {
		if (options.accepts[kind] === 'into') {
			return 'into';
		}

		const box = (event.currentTarget as HTMLElement).getBoundingClientRect();

		return event.clientY < box.top + box.height / 2 ? 'before' : 'after';
	}

	return {
		over,
		onDragOver(event: DragEvent) {
			const kind = event.defaultPrevented ? undefined : kindIn(event);

			if (kind) {
				event.preventDefault();
				setOver(placeOf(event, kind));
			} else {
				setOver(undefined);
			}
		},
		onDragLeave(event: DragEvent) {
			const target = event.currentTarget as HTMLElement;

			if (!target.contains(event.relatedTarget as Node | null)) {
				setOver(undefined);
			}
		},
		onDrop(event: DragEvent) {
			const kind = event.defaultPrevented ? undefined : kindIn(event);

			setOver(undefined);

			if (kind) {
				event.preventDefault();
				options.drop(
					{ kind, value: event.dataTransfer?.getData(TYPES[kind]) ?? '' },
					placeOf(event, kind),
				);
			}
		},
	};
}
