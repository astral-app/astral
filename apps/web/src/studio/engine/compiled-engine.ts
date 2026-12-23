import engineUrl from '../../../../../target/studio/preview.wasm?url';

/** The studio's engine, compiled, and what tells one build of it from another. */
export type CompiledEngine = { module: WebAssembly.Module; identity: string };

function identityOf(response: Response): string {
	const header = (name: string) => response.headers.get(name) ?? '';

	return [response.url, header('etag'), header('last-modified'), header('content-length')].join(
		'|',
	);
}

async function compile(): Promise<CompiledEngine> {
	const response = await fetch(engineUrl);
	const identity = identityOf(response);

	return { module: await WebAssembly.compileStreaming(response), identity };
}

let compiled: Promise<CompiledEngine> | undefined;

/**
 * Fetches and compiles the engine once for the page. The editor runs it, and workers take the compiled module.
 * @returns The compiled engine.
 */
export function compiledEngine(): Promise<CompiledEngine> {
	compiled ??= compile();
	compiled.catch(() => {
		compiled = undefined;
	});

	return compiled;
}
