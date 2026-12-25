import { mock } from 'bun:test';

class SilentPhone {
	addonId = 'draft';
	problem = null;
	activity = { entries: [] };
	phone = { save: async () => undefined };
	runs() {}
	onProblem() {}
	onActivity() {}
	hold() {}
	async reload() {}
	async start() {}
}

mock.module('~/studio/engine/compiled-engine', () => ({ compiledEngine: () => undefined }));
mock.module('~/studio/engine/engine', () => ({
	engine: { tool: () => null, test: () => '' },
	onEngineReplaced: () => () => undefined,
}));
mock.module('~/studio/engine/tools', () => ({
	apiEntries: () => new Map(),
	apiVersion: () => '0.1.0',
	apiVersions: () => [],
	bundleProblems: () => [],
	costHints: () => [],
	enumLiterals: () => [],
	format: (text: string) => text,
	manifestProblems: () => [],
	neededApi: () => '0.1.0',
	parseToml: (text: string) => JSON.parse(text || '{}') as object,
	readTheme: (text: string) =>
		text
			? (JSON.parse(text) as object)
			: { name: 'My Theme', colors: [], elements: [], extra: {} },
	resolvePalette: () => ({ tokens: {}, raw: {} }),
	stringifyToml: (table: object) => JSON.stringify(table),
	tapMacro: () => '',
	writeTheme: (theme: object) => JSON.stringify(theme),
}));
mock.module('~/studio/engine/checker', () => ({
	checkFile: async () => ({ warnings: [], problems: [] }),
}));
mock.module('~/studio/assets', () => ({ assetUrl: (path: string) => path }));
mock.module('~/studio/sim/icons', () => ({ setIconOverrides: () => undefined }));
mock.module('~/studio/engine/preview', () => ({ uiAudit: async () => [] }));
mock.module('~/studio/examples', () => ({ examples: { Hello: 'print("hello")' } }));
mock.module('~/studio/lessons/lessons', () => ({ lessonNamed: () => undefined }));
mock.module('~/studio/phone-control', () => ({ PhoneControl: SilentPhone }));

const { Session } = await import('~/studio/session');
const { Studio } = await import('~/studio/studio');
const { Workspace } = await import('~/studio/workspace/workspace');

/**
 * Opens the studio without its engine, on an addon that is in no project yet.
 * @returns Its editor, builders and projects.
 */
export function openStudio() {
	const session = new Session();
	const studio = new Studio();
	const workspace = new Workspace(session, studio);

	return { session, studio, workspace };
}
