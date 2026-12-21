local buttons, mounted, saved = {}, nil, {}
local stores = {
	composer = {
		{ id = "a/one", label = "One", icon = "", plugin = "A", dock = false },
		{ id = "b/two", label = "Two", icon = "", plugin = "B", dock = false },
		{ id = "c/three", label = "Three", icon = "", plugin = "C", dock = true },
	},
	message_menu = {
		{ id = "a/View Raw", label = "View Raw", icon = "", plugin = "A", place = "top" },
		{ id = "b/Translate", label = "Translate", icon = "", plugin = "B", place = "before_delete" },
	},
}

local fn copy(items)
	local result = {}
	for index, item in ipairs(items) do
		local clone = {}
		for key, value in pairs(item) do
			clone[key] = value
		end
		result[index] = clone
	end
	return result
end

local fn element(kind)
	return fn(first, second)
		return { type = kind, first = first, second = second }
	end
end

astral = {
	i18n = { t = |key| -> key },
	SheetColor = { Primary = "primary", Muted = "muted" },
	SheetItemType = { Heading = "heading", Row = "row" },
	ButtonStyle = { Secondary = "secondary" },
	settings = {
		button = fn(key, _, callback)
			buttons[key] = callback
		end,
	},
	ui = {
		build = { icon = element("icon"), row = element("row"), column = element("column"), text = element("text"), heading = element("heading"), buttons = element("buttons") },
		arrangement = |kind| -> copy(stores[kind]),
		arrange = fn(kind, items)
			saved[kind] = copy(items)
			stores[kind] = copy(items)
		end,
		mount = fn(render, state, actions)
			mounted = { render = render, state = state, actions = actions }
		end,
	},
}

dofile(arg[1])

local fn act(name, index)
	local changes = mounted.actions[name](mounted.state, "", tostring(index))
	for key, value in pairs(changes or {}) do
		mounted.state[key] = value
	end
end

local fn ids(items)
	local result = {}
	for index, item in ipairs(items) do
		result[index] = item.id
	end
	return table.concat(result, ",")
end

buttons.composer()
local sheet = mounted.render(mounted.state)
assert(sheet.title == "COMPOSER", "opens the composer editor")
assert(sheet.items[1].first == "IN_COMPOSER", "groups composer buttons first")
local first_row = sheet.items[2]
assert(
	first_row.type == astral.SheetItemType.Row and first_row.first.action == "pick:1",
	"a row picks its item up"
)
assert(first_row.second[1].first == "drag", "rows lead with Discord's drag handle")

act("pick", 1)
sheet = mounted.render(mounted.state)
assert(sheet.items[3].first.action == "drop:2", "other rows become drop targets")
act("pick", 2)
assert(mounted.state.picked == 2, "picking another row moves the pick")
act("drop", 1)
assert(ids(saved.composer) == "b/two,a/one,c/three" and not mounted.state.picked, "drops above a row in the same group")

act("pick", 1)
act("drop", 3)
assert(ids(saved.composer) == "a/one,b/two,c/three" and saved.composer[2].dock == true, "drops above a row in another group")

act("pick", 3)
act("end", 1)
assert(ids(saved.composer) == "a/one,c/three,b/two" and saved.composer[2].dock == false, "drops at the end of a group")

act("pick", 2)
act("pick", 2)
assert(not mounted.state.picked, "tapping the picked row puts it back")

buttons.message_menu()
act("pick", 2)
act("drop", 1)
assert(ids(saved.message_menu) == "b/Translate,a/View Raw" and saved.message_menu[1].place == "top", "moves a row from above Delete to the top")
act("pick", 2)
act("end", 3)
assert(saved.message_menu[2].id == "a/View Raw" and saved.message_menu[2].place == "hidden", "hides a row by dropping it in the hidden group")
local hidden_sheet = mounted.render(mounted.state)
local headings = {}
for _, item in ipairs(hidden_sheet.items) do
	if item.type == astral.SheetItemType.Heading then
		headings[#headings + 1] = item.first
	end
end
assert(table.concat(headings, ",") == "AT_TOP,ABOVE_DELETE,HIDDEN", "shows a hidden group after the visible ones")
act("pick", 2)
act("end", 1)
assert(saved.message_menu[2].place == "top", "shows a hidden row again at the top")
print("arrange ok")
