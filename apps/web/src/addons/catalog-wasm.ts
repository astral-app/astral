// The listing's search, filters and sort, which run in Rust: crates/catalog, built to target/studio/catalog.wasm.
import { listingWasm } from 'virtual:astral-addons/listing-wasm';

import type { AddonFilter } from './filters';
import type { Addon } from './types';

type Exports = {
	memory: WebAssembly.Memory;
	catalog_alloc: (size: number) => number;
	catalog_free: (pointer: number, size: number) => void;
	catalog_result_length: () => number;
	catalog_load: (pointer: number, length: number) => number;
	catalog_list: (pointer: number, length: number) => number;
};

export type CatalogQuery = {
	kinds: string[];
	q?: string;
	sort?: 'updated' | 'created' | 'name';
	filters: AddonFilter[];
	now: number;
};

const encoder = new TextEncoder();
const decoder = new TextDecoder();

function decodeBase64(text: string): Uint8Array<ArrayBuffer> {
	const binary = atob(text);
	const bytes = new Uint8Array(binary.length);

	for (let index = 0; index < binary.length; index++) bytes[index] = binary.charCodeAt(index);

	return bytes;
}

function instantiate(): Exports {
	const module = new WebAssembly.Module(decodeBase64(listingWasm));

	return new WebAssembly.Instance(module, {}).exports as Exports;
}

function call(exports: Exports, text: string, run: (pointer: number, length: number) => number) {
	const bytes = encoder.encode(text);
	const pointer = exports.catalog_alloc(bytes.length);
	new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);

	try {
		return run(pointer, bytes.length);
	} finally {
		exports.catalog_free(pointer, bytes.length);
	}
}

/**
 * Loads addons into the Rust listing once; later queries return indexes into this array.
 * @param addons The addons with their tags already worked out.
 * @param tagsOf Reads an addon's tags.
 * @returns A function that lists the indexes matching a query, in order.
 */
export function catalogIndex(addons: Addon[], tagsOf: (addon: Addon) => string[]) {
	const exports = instantiate();
	const rows = addons.map((addon) => ({
		id: addon.id,
		kind: addon.kind,
		name: addon.name,
		description: addon.description,
		authors: addon.authors.map((author) => author.name),
		tags: tagsOf(addon),
		updated: addon.updated ?? null,
		created: addon.created ?? null,
		updated_ms: addon.updated === undefined ? null : Date.parse(addon.updated),
	}));

	call(exports, JSON.stringify(rows), exports.catalog_load);

	return (query: CatalogQuery): number[] => {
		const pointer = call(exports, JSON.stringify(query), exports.catalog_list);
		const length = exports.catalog_result_length();

		return JSON.parse(
			decoder.decode(new Uint8Array(exports.memory.buffer, pointer, length)),
		) as number[];
	};
}
