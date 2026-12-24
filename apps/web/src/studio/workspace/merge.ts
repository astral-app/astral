import type { CloudState, SavedAddon } from './projects';

type StoredProject = CloudState['collections'][number];
type Stamped = { id: string; updated: number };

const DAY_MS = 86_400_000;
const TOMBSTONE_MS = 90 * DAY_MS;

function stamp({ updated }: Stamped): number {
	return updated ?? 0;
}

function newer<T extends Stamped>(ours: T, theirs: T): T {
	if (stamp(ours) !== stamp(theirs)) {
		return stamp(ours) > stamp(theirs) ? ours : theirs;
	}

	return JSON.stringify(ours) >= JSON.stringify(theirs) ? ours : theirs;
}

function byId<T extends Stamped>(first: T[], second: T[], pick: (first: T, second: T) => T): T[] {
	const others = new Map(second.map((entry) => [entry.id, entry]));
	const known = new Set(first.map(({ id }) => id));

	return [
		...first.map((entry) => {
			const other = others.get(entry.id);

			return other ? pick(entry, other) : entry;
		}),
		...second.filter(({ id }) => !known.has(id)),
	];
}

function newerProject(ours: StoredProject, theirs: StoredProject): StoredProject {
	const latest = newer(ours, theirs);
	const other = latest === ours ? theirs : ours;

	return {
		...latest,
		expanded: ours.expanded,
		plugins: byId(latest.plugins, other.plugins, newer),
	};
}

function homes(projects: StoredProject[]): Map<string, StoredProject> {
	const found = new Map<string, { home: StoredProject; at: number }>();

	for (const home of projects) {
		for (const addon of home.plugins) {
			if (stamp(addon) > (found.get(addon.id)?.at ?? -1)) {
				found.set(addon.id, { home, at: stamp(addon) });
			}
		}
	}

	return new Map([...found].map(([id, { home }]) => [id, home]));
}

/**
 * Puts two copies of the projects together the way the account's service does: the newest of each wins, and
 * what was deleted stays deleted unless it was changed later.
 * @param ours This copy, whose folded projects stay folded.
 * @param theirs The other copy.
 * @returns The projects and tombstones of both.
 */
export function mergeStates(ours: CloudState, theirs: CloudState): CloudState {
	const deleted = { ...theirs.deleted };

	for (const [id, at] of Object.entries(ours.deleted)) {
		deleted[id] = Math.max(at, deleted[id] ?? 0);
	}

	const alive = (entry: Stamped) =>
		deleted[entry.id] === undefined || deleted[entry.id] < stamp(entry);
	const projects = byId(ours.collections, theirs.collections, newerProject).filter(alive);
	const homeOf = homes(projects);
	const oldest = Date.now() - TOMBSTONE_MS;

	return {
		collections: projects.map((project) => ({
			...project,
			plugins: project.plugins.filter(
				(addon) => alive(addon) && homeOf.get(addon.id) === project,
			),
		})),
		deleted: Object.fromEntries(Object.entries(deleted).filter(([, at]) => at > oldest)),
	};
}

/**
 * Every addon in a copy of the projects.
 * @param state The copy.
 * @returns The addons by id.
 */
export function addonsById(state: CloudState): Map<string, SavedAddon> {
	return new Map(
		state.collections.flatMap(({ plugins }) => plugins.map((addon) => [addon.id, addon])),
	);
}
