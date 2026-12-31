import { expect, test } from 'bun:test';

import { studioOutput } from '../../../build/studio-output';
import { ShaderChecker } from '~/studio/builders/shader-checker';

import listed from '../../../../../crates/shader/tests/data/shaders.toml';

type Listed = { shaders: { name: string; line?: number; source: string }[] };

const module = new WebAssembly.Module(
	await Bun.file(studioOutput('shader-check.wasm', 'site-wasm', 'shader-check')).arrayBuffer(),
);
const checker = new ShaderChecker(module);

for (const { name, line, source } of (listed as unknown as Listed).shaders) {
	test(`the studio and the catalog judge ${name} the same`, () => {
		const problem = checker.problem(source);

		if (line === undefined) {
			expect(problem).toBe('');
		} else {
			expect(/^line (\d+): /.exec(problem)?.[1] ?? '0').toBe(String(line));
			expect(problem).not.toBe('');
		}
	});
}

for (const shader of ['aurora-veil', 'deep-tide', 'ember-drift']) {
	test(`the catalog's ${shader} can be drawn`, async () => {
		const file = Bun.file(
			`${import.meta.dir}/../../../../../packages/addons/shaders/${shader}/shader.wgsl`,
		);

		expect(checker.problem(await file.text())).toBe('');
	});
}
