import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig, type Plugin } from "vite";

const root = import.meta.dirname;
const previewEngine = `${root}/../../packages/playground/preview.wasm`;

function servePreviewEngine(): Plugin {
	return {
		name: "serve-preview-engine",
		configureServer(server) {
			server.middlewares.use("/playground/preview.wasm", async (_request, response) => {
				const file = Bun.file(previewEngine);
				if (!(await file.exists())) {
					response.statusCode = 404;
					response.end("run cargo astral playground build --preview");
					return;
				}
				response.setHeader("Content-Type", "application/wasm");
				response.end(new Uint8Array(await file.arrayBuffer()));
			});
		},
	};
}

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
	plugins: [svelte(), preloadPluto(), servePreviewEngine()],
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
