import { plugin } from 'bun';

import { studioOutput } from '../build/studio-output';

const rules = studioOutput('projects.wasm', 'site-wasm', 'projects');

plugin({
	name: 'inline project rules',
	setup(build) {
		build.onLoad({ filter: /projects\.wasm/ }, async () => {
			const file = Bun.file(rules);
			const text = `data:application/wasm;base64,${(await file.bytes()).toBase64()}`;

			return { loader: 'js', contents: `export default ${JSON.stringify(text)};` };
		});
	},
});
