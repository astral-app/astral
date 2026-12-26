import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';

import { astralCommand } from './astral-command.ts';

const repoRoot = resolve(import.meta.dirname, '../../..');

/**
 * Runs the astral CLI from the repository root.
 * @param words The arguments.
 */
export function runAstral(words: string[]) {
	const [command, ...first] = astralCommand();

	execFileSync(command, [...first, ...words], { cwd: repoRoot, stdio: 'inherit' });
}

export function studioOutput(name: string, ...words: string[]): string {
	const path = resolve(repoRoot, 'target/studio', name);

	if (!existsSync(path)) {
		runAstral(words);
	}

	return path;
}
