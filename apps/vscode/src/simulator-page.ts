import type { Plugin } from './plugin-folder';

export const SOURCE_MESSAGE = 'astral.source';

function toBase64Url(bytes: Uint8Array): string {
	return Buffer.from(bytes)
		.toString('base64')
		.replaceAll('+', '-')
		.replaceAll('/', '_')
		.replace(/=+$/, '');
}

/**
 * A studio link carrying a plugin in its `#p=` fragment, the way the studio's share links do.
 * @param page The studio page: `/studio`, or `/studio/phone` for the simulator alone.
 * @param plugin The plugin and all its files.
 * @param base The studio's origin.
 * @returns The link.
 */
export async function studioLink(
	page: string,
	plugin: Plugin,
	base = 'https://astral.llc',
): Promise<string> {
	const packed = await new Response(
		new Blob([JSON.stringify(plugin)])
			.stream()
			.pipeThrough(new CompressionStream('deflate-raw')),
	).arrayBuffer();

	return `${base.replace(/\/+$/, '')}${page}#p=${toBase64Url(new Uint8Array(packed))}`;
}

function attribute(text: string): string {
	return text.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;');
}

/**
 * The webview page that frames the studio's simulator and forwards newer source to it.
 * @param link The simulator link with the plugin it starts on.
 * @param nonce The nonce its one script carries.
 * @returns The HTML.
 */
export function simulatorHtml(link: string, nonce: string): string {
	const origin = new URL(link).origin;

	return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src ${attribute(origin)}; style-src 'unsafe-inline'; script-src 'nonce-${nonce}';">
<style>html, body, iframe { margin: 0; width: 100%; height: 100vh; border: 0; background: #0b0b14; }</style>
</head>
<body>
<iframe id="phone" src="${attribute(link)}" allow="clipboard-write; autoplay"></iframe>
<script nonce="${nonce}">
const phone = document.getElementById('phone');
window.addEventListener('message', (event) => {
	if (event.data && event.data.kind === '${SOURCE_MESSAGE}') {
		phone.contentWindow.postMessage(event.data, '${origin}');
	}
});
</script>
</body>
</html>`;
}
