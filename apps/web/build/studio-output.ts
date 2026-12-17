import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';

const repoRoot = resolve(import.meta.dirname, '../../..');

const [command = 'cargo', ...first] = process.env.ASTRAL_CLI
	? [process.env.ASTRAL_CLI]
	: ['cargo', 'astral'];

/**
 * Runs the astral CLI from the repository root: a built one named by `ASTRAL_CLI`, otherwise through cargo.
 * @param words The arguments.
 */
export function runAstral(words: string[]) {
	execFileSync(command, [...first, ...words], { cwd: repoRoot, stdio: 'inherit' });
}

export function studioOutput(name: string, ...words: string[]): string {
	const path = resolve(repoRoot, 'target/studio', name);

	if (!existsSync(path)) {
		runAstral(words);
	}

	return path;
}
