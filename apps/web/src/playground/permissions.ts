function sharedByNamespace(map: Map<string, string>): Map<string, string | null> {
	const namespaces = new Map<string, string | null>();

	for (const [path, permission] of map) {
		const parent = path.slice(0, path.lastIndexOf('.'));
		const seen = namespaces.get(parent);

		namespaces.set(parent, seen === undefined || seen === permission ? permission : null);
	}

	return namespaces;
}

const EVENT_NAME = /["']([a-z]+(?:[._][a-z]+)*\.[a-z]+(?:[._][a-z]+)*)["']/g;

function pascalCase(name: string): string {
	return name
		.split(/[._]/)
		.map((part) => part.charAt(0).toUpperCase() + part.slice(1))
		.join('');
}

/**
 * Reads permissions.toml into a map from SDK path to permission, filling in namespaces that share one.
 * @param toml The text of permissions.toml.
 * @returns The map.
 */
export function permissionsMap(toml: string): Map<string, string> {
	const map = new Map<string, string>();

	for (const match of toml.matchAll(/^"([^"]+)" = "([^"]+)"$/gm)) map.set(match[1], match[2]);

	for (const [namespace, permission] of sharedByNamespace(map)) {
		if (permission && !map.has(namespace)) {
			map.set(namespace, permission);
		}
	}

	return map;
}

/**
 * The permissions a plugin's source needs.
 * @param source The source.
 * @param map The permissions map.
 * @returns The sorted permissions.
 */
export function permissionsFor(source: string, map: Map<string, string>): string[] {
	const needed = new Set<string>();

	for (const match of source.matchAll(/astral(?:\.\w+)+/g)) {
		const parts = match[0].split('.');

		for (let size = parts.length; size >= 2; size -= 1) {
			const permission = map.get(parts.slice(0, size).join('.'));

			if (permission) {
				if (permission !== 'internal') {
					needed.add(permission);
				}

				break;
			}
		}
	}

	for (const [, name] of source.matchAll(EVENT_NAME)) {
		const permission = map.get(`astral.Event.${pascalCase(name)}`);

		if (permission) {
			needed.add(permission);
		}
	}

	return [...needed].sort();
}
