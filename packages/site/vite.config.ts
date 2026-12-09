import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig, type Plugin } from "vite";

const root = import.meta.dirname;

function preloadPluto(): Plugin {
	return {
		name: "preload-pluto",
		transformIndexHtml: {
			order: "post",
			handler(html, context) {
				const wasm = Object.keys(context.bundle ?? {}).find((name) => /pluto-[^/]*\.wasm$/.test(name));
				if (!wasm || !context.filename.endsWith("playground/index.html")) return html;
				return [{ tag: "link", attrs: { rel: "preload", href: `/${wasm}`, as: "fetch", type: "application/wasm", crossorigin: "" }, injectTo: "head" }];
			},
		},
	};
}

export default defineConfig({
	plugins: [svelte(), preloadPluto()],
	base: "/",
	build: {
		outDir: "dist",
		emptyOutDir: true,
		target: "es2022",
		rollupOptions: {
			input: {
				home: `${root}/index.html`,
				discord: `${root}/discord/index.html`,
				playground: `${root}/playground/index.html`,
			},
		},
	},
	server: { fs: { allow: [`${root}/../..`] } },
});
