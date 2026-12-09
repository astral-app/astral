import { Callout, Code, CodeBlock, DataTable, H2, Steps } from "../blocks";
import { links } from "~/site/data";

const counter = `local b = astral.ui.build
astral.ui.mount(fn(state)
	return {
		title = "Counter",
		items = { b.heading(tostring(state.count)), state.count > 3 and b.text("That's a lot") },
		footer = { b.button("Add", "add") },
	}
end, { count = 0 }, {
	add = fn(state)
		return { count = state.count + 1 }
	end,
})`;

const asyncExample = `astral.async(fn()
	local response = astral.await(astral.discord.request, { path = "/users/@me" })
	if response.ok and astral.await(astral.ui.confirm, { title = "Continue?" }) then
		astral.sleep(500)
		astral.ui.toast("Done")
	end
end)`;

export function FirstPlugin() {
	return (
		<>
			<p>
				Plugins are <a href="https://pluto-lang.org">Pluto</a> files, a superset of Lua 5.5. astral's Pluto also reads{" "}
				<Code>fn</Code> as <Code>function</Code>, and plain Lua still runs.
			</p>
			<H2 id="playground">Start in the playground</H2>
			<p>
				The <a href={links.playground}>playground</a> runs your <Code>main.lua</Code> in Pluto compiled to WebAssembly against a
				simulated Discord app. Every keystroke re-runs the plugin, and Export downloads a plugin folder with a manifest listing
				the permissions your code uses.
			</p>
			<CodeBlock code={counter} title="main.lua" />
			<p>
				<Code>astral.ui.mount</Code> keeps a sheet in step with state: an action's returned table is merged into the state
				before the sheet redraws.
			</p>
			<H2 id="on-a-device">On a device</H2>
			<Steps
				items={[
					{ title: "Scaffold a plugin", note: "astral create <id>" },
					{ title: "Write it", note: "Against the astral API" },
					{ title: "Hot reload on save", note: "astral dev watch <folder>" },
				]}
			/>
			<Callout>
				Turn on <strong>Developer mode</strong> first: developer pushes are unsigned, and unsigned plugins only run with it on.
			</Callout>
			<H2 id="async">Waiting on things</H2>
			<p>
				Calls that take a callback can be awaited inside <Code>astral.async</Code>, so a plugin reads top to bottom.
			</p>
			<CodeBlock code={asyncExample} title="main.lua" />
		</>
	);
}

export function Sandbox() {
	return (
		<>
			<p>astral runs no native plugin code, so a plugin works the same on jailbroken and sideloaded installs and can't crash Discord.</p>
			<H2 id="limits">Limits</H2>
			<DataTable
				head={["Limit", "Value"]}
				rows={[
					["State", "Each plugin gets its own lua_State with base, table, string, math, utf8 and coroutine."],
					["Memory", "An 8 MB heap per plugin."],
					["Time", "200,000 instructions per call."],
					["Errors", "Five errors stop the plugin, and its card shows the error."],
					["Removed", "dofile, loadfile, load, require and collectgarbage."],
				]}
			/>
			<H2 id="package">Package layout</H2>
			<DataTable
				head={["File", "Rule"]}
				rows={[
					[<Code>manifest.toml</Code>, "id, name, description, authors, version and main."],
					[<Code>main.lua</Code>, "At most 256 KB."],
					[<Code>**/*.lua</Code>, "Modules loaded with require, at most 1 MB together."],
					[<Code>tests/*.lua</Code>, "Run by astral test against a mocked astral table."],
				]}
			/>
			<H2 id="signing">Signing</H2>
			<p>
				Marketplace plugins and the catalog are signed with astral's Ed25519 key. A plugin's signature lists the SHA-256 of its
				manifest, every Lua file outside <Code>tests/</Code> and every translation, and installs download exactly the files it
				names. Downloads are verified before they're written.
			</p>
			<Callout tone="warn">Unsigned plugins stay off, marked "unsigned", unless Developer mode is on.</Callout>
		</>
	);
}
