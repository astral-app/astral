import { plugin } from 'bun';

import { studioOutput } from '../build/studio-output';

plugin({
	name: 'inline project rules',
	setup(build) {
		build.onLoad({ filter: /projects\.wasm/ }, async () => {
			const file = Bun.file(studioOutput('projects.wasm', 'site-wasm', 'projects'));
			const text = `data:application/wasm;base64,${(await file.bytes()).toBase64()}`;

			return { loader: 'js', contents: `export default ${JSON.stringify(text)};` };
		});
	},
});
