const STORAGE_KEY = 'astral.playground.tests';

export const TEST_FILE = 'tests/plugin-test.lua';

export const PHONE_TEST_FILE = 'tests/phone/found-test.lua';

export const STARTER_TEST = `local toasts = {}
local timers = {}

astral = {
	log = fn() end,
	settings = {
		section = fn()
			return {
				switch = fn(_, _, _, fallback) return fallback end,
				choice = fn(_, _, _, _, fallback) return fallback end,
				number = fn(_, _, _, fallback) return fallback end,
			}
		end,
		number = fn(_, _, options) return options.default end,
		option = fn(value) return value end,
		get = fn(_, fallback) return fallback end,
		on_change = fn() end,
	},
	discord = {
		me = fn() return "1" end,
		user = fn(id) return { id = id, username = "adrian" } end,
	},
	ui = { decorate = fn() end },
	time = { after = fn(delay, run) timers[#timers + 1] = { delay = delay, run = run } end },
	toasts = { success = fn(title, options) toasts[#toasts + 1] = { title = title, options = options } end },
}

dofile(arg[1])

for _, timer in ipairs(timers) do
	timer.run()
end

assert(#toasts > 0, "the plugin shows a toast")
print("ok: " .. toasts[1].title)
`;

type Stored = Record<string, string>;

/** The tests saved in this browser, or none on a first visit or unreadable storage. */
function readStored(): Stored {
	try {
		const text = localStorage.getItem(STORAGE_KEY);

		return text ? (JSON.parse(text) as Stored) : {};
	} catch {
		return {};
	}
}

/** Test files this browser kept before a plugin had files of its own. */
export class TestStore {
	private readonly stored = readStored();

	/**
	 * A plugin's test source, the starter test when it has none yet.
	 * @param plugin The plugin's id, or `draft`.
	 * @returns The test source.
	 */
	source(plugin: string): string {
		return this.stored[plugin] ?? STARTER_TEST;
	}

	/**
	 * Whether the plugin has a test of its own, not just the starter.
	 * @param plugin The plugin's id, or `draft`.
	 * @returns True when its test was edited.
	 */
	has(plugin: string): boolean {
		return plugin in this.stored;
	}
}

export const testStore = new TestStore();
