
import type { Positions } from "./flow/scene.ts";

export type Shared = { title: string; source: string; positions?: Positions };

const PREFIX = "#p=";

export function isSharedLink(hash = location.hash): boolean {
	return hash.startsWith(PREFIX);
}

async function through(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
	return new Uint8Array(await new Response(new Blob([bytes as BlobPart]).stream().pipeThrough(stream)).arrayBuffer());
}

function toBase64Url(bytes: Uint8Array): string {
	let binary = "";
	for (const byte of bytes) binary += String.fromCharCode(byte);
	return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array {
	return Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (character) => character.charCodeAt(0));
}

function isShared(value: unknown): value is Shared {
	const candidate = value as Partial<Shared> | null;
	return typeof candidate?.source === "string" && typeof candidate.title === "string";
}

export async function sharedLink(shared: Shared): Promise<string> {
	const packed = await through(new TextEncoder().encode(JSON.stringify(shared)), new CompressionStream("deflate-raw"));
	return `${location.origin}${location.pathname}${PREFIX}${toBase64Url(packed)}`;
}

export async function readShared(hash = location.hash): Promise<Shared | undefined> {
	if (!isSharedLink(hash)) return undefined;
	try {
		const bytes = await through(fromBase64Url(hash.slice(PREFIX.length)), new DecompressionStream("deflate-raw"));
		const parsed: unknown = JSON.parse(new TextDecoder().decode(bytes));
		return isShared(parsed) ? parsed : undefined;
	} catch {
		return undefined;
	}
}
