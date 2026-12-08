import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

const root = import.meta.dirname;

export default defineConfig({
	plugins: [svelte()],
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
	server: { fs: { allow: [`${root}/..`] } },
});
