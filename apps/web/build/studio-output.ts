import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';

const repoRoot = resolve(import.meta.dirname, '../../..');

export function studioOutput(name: string, ...command: string[]): string {
	const path = resolve(repoRoot, 'target/studio', name);

	if (!existsSync(path)) {
		execFileSync('cargo', ['astral', ...command], { cwd: repoRoot, stdio: 'inherit' });
	}

	return path;
}
