local transform
local stored = {}
local buttons = {}
local sheets = {}
local toasts = {}
local clipboard
local encoded = {}

local fn sheet_handle(spec, handler)
	local handle = { spec = spec, handler = handler, closed = false }
	fn handle:update(next_spec)
		self.spec = next_spec
	end
	fn handle:close()
		self.closed = true
		self.handler("closed", "")
	end
	sheets[#sheets + 1] = handle
	return handle
end

local Section = {}
Section.__index = Section
fn Section.button(_, key, _, callback)
	buttons[key] = callback
end

astral = {
	i18n = {
		t = fn(key, values)
			if key == "RULES_SECTION_TITLE" then
				return $"{values.title} · {values.count}"
			end
			return key
		end,
	},
	time = {
		now_ms = || -> 1,
	},
	storage = {
		get = fn(key, fallback)
			if stored[key] == nil then
				return fallback
			end
			return stored[key]
		end,
		set = fn(key, value)
			stored[key] = value
		end,
	},
	settings = {
		section = |title| -> setmetatable({ title = title }, Section),
	},
	json = {
		array = || -> {},
		encode = fn(value)
			local key = "json:" .. (#encoded + 1)
			encoded[#encoded + 1] = value
			return key
		end,
		decode = fn(value)
			local index = tonumber(value:match("^json:(%d+)$"))
			if not index then
				error("invalid json")
			end
			return encoded[index]
		end,
	},
	ui = {
		sheet = sheet_handle,
		toast = fn(title)
			toasts[#toasts + 1] = title
		end,
		copy = fn(value)
			clipboard = value
			return true
		end,
		paste = || -> clipboard,
	},
	messages = {
		transform = fn(callback)
			transform = callback
		end,
	},
}

dofile(arg[1])

assert(transform("teh", {}) == nil)

buttons.stringRules()
local list = sheets[#sheets]
assert(list.spec.title == "TEXT_RULES_TITLE · 0")
assert(list.spec.items[1].text == "NO_RULES_YET")
assert(list.spec.header[1].buttons[1].action == "add")

list.handler("add", "")
local editor = sheets[#sheets]
assert(editor.spec.title == "NEW_TEXT_RULE")
assert(editor.spec.items[2].items[2].key == "find")
editor.handler("change:find", "teh")
editor.handler("change:replace", "the")
editor.handler("save", "")
assert(editor.closed)
assert(list.spec.title == "TEXT_RULES_TITLE · 1")
assert(list.spec.items[1].action:match("^edit:"))
assert(stored.ruleset.stringRules[1].find == "teh")

assert(transform("teh cat", { channel_id = "1" }) == "the cat")
assert(transform("teh cat", { channel_id = "1102784112584040479" }) == nil)

buttons.regexRules()
local regex_list = sheets[#sheets]
regex_list.handler("add", "")
local regex_editor = sheets[#sheets]
regex_editor.handler("change:find", [[/(\d+)kg/]])
regex_editor.handler("change:replace", "$1 kilograms")
regex_editor.handler("change:onlyIfIncludes", "weight")
regex_editor.handler("save", "")
assert(transform("weight 5kg", {}) == "weight 5 kilograms")
assert(transform("5kg", {}) == nil)
regex_list.handler("add", "")
local shout_editor = sheets[#sheets]
shout_editor.handler("change:find", "/HELLO/gi")
shout_editor.handler("change:replace", "<$&>")
shout_editor.handler("save", "")
assert(transform("hello Hello", {}) == "<hello> <Hello>")

list.handler(list.spec.items[1].action, "")
local edit = sheets[#sheets]
assert(edit.spec.title == "EDIT_RULE")
assert(edit.spec.items[2].items[2].value == "teh")
edit.handler("delete", "")
assert(#stored.ruleset.stringRules == 0)
assert(list.spec.title == "TEXT_RULES_TITLE · 0")

buttons.test()
local tester = sheets[#sheets]
tester.handler("change:example", "weight 2kg")
assert(tester.spec.items[3].text == "weight 2 kilograms")
assert(tester.spec.items[1].items[2].key == "example")

buttons.export()
assert(toasts[#toasts] == "RULESET_COPIED")
local exported = encoded[tonumber(clipboard:match("%d+"))]
assert(exported.version == 1 and exported.regexRules[1].find == [[/(\d+)kg/]])

stored.ruleset = nil
clipboard = "not json"
buttons.import()
assert(toasts[#toasts] == "IMPORT_FAILED")
clipboard =
	astral.json.encode({ version = 1, stringRules = { { find = "brb", replace = "be right back" } }, regexRules = {} })
buttons.import()
assert(toasts[#toasts] == "RULESET_IMPORTED")
assert(transform("brb", {}) == "be right back")

local long_word = "a" .. string.rep("é", 600)
clipboard = astral.json.encode({ version = 1, stringRules = { { find = long_word, replace = "" } }, regexRules = {} })
buttons.import()
assert(stored.ruleset.stringRules[1].find == "a" .. string.rep("é", 511), "a long rule is cut after a whole letter")

print("text-replace ok")
