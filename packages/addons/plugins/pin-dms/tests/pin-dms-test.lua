local ROW <const> = "dm.row:"
local values = {}
local storage = {}
local listeners = {}
local timers = {}
local patches = {}
local toasts = {}
local rows = { "1", "2", "3", "4" }
local me = "me"
local haptics = 0
local order, build_headers, press_header, menu_press, menu_options, open_settings, on_gateway
local sheet, view
local fn item(type)
	return |label, action, options| -> { type = type, label = label, action = action, disabled = options?.disabled }
end
astral = {
	InsertNodeType = { View = "view", Text = "text", Image = "image" },
	SheetItemType = { Input = "input" },
	ButtonStyle = { Primary = "primary", Secondary = "secondary", Danger = "danger" },
	Align = { Center = "center" },
	Justify = { End = "end" },
	Event = { Gateway = "gateway" },
	DispatchType = { Ready = "ready", MessageCreate = "message", ChannelCreate = "create", ChannelDelete = "delete" },
	i18n = {
		t = |key, options| -> options?.name and $"{key} {options.name}" or options?.number and $"{key} {options.number}" or key,
	},
	discord = { me = || -> me },
	storage = {
		get = fn(key, default)
			local value = storage[key]
			return value == nil and default or value
		end,
		set = fn(key, value)
			storage[key] = value
		end,
	},
	settings = {
		values = values,
		option = |value| -> value,
		choice = fn(key, _label, _options, default)
			values[key] = default
		end,
		button = fn(_key, _label, func)
			open_settings = func
		end,
		on_change = fn(key, func)
			listeners[key] = func
		end,
	},
	time = {
		after = fn(_ms, func)
			timers[#timers + 1] = func
		end,
	},
	events = {
		on = fn(_event, func)
			on_gateway = func
		end,
	},
	ui = {
		build = {
			button = item("button"),
			heading = item("heading"),
			spacer = item("spacer"),
			row = item("row"),
			column = |options| -> options,
		},
		row_keys = || -> rows,
		order_rows = fn(prefix, keys)
			assert(prefix == ROW, "orders the DM rows")
			order = keys
		end,
		refresh = fn() end,
		patch = fn(selector, func)
			patches[selector.path] = func
		end,
		insert = fn(_selector, func, on_press)
			build_headers, press_header = func, on_press
		end,
		menu_action = fn(_label, func, options)
			menu_press, menu_options = func, options
		end,
		haptic = fn()
			haptics += 1
		end,
		toast = fn(text)
			toasts[#toasts + 1] = text
		end,
		mount = fn(render, _state, actions)
			view = { spec = render(), actions = actions }
			view.press = fn(action, id)
				if actions[action](nil, nil, id) then
					view.spec = render()
				end
			end
			return { close = fn()
				view = nil
			end }
		end,
		sheet = fn(spec, handler)
			sheet = { spec = spec, handler = handler }
			return {
				update = fn(_self, changed)
					sheet.spec = changed
				end,
				close = fn()
					sheet = nil
				end,
			}
		end,
	},
}
dofile(arg[1])

local fn run_timers()
	local due = timers
	timers = {}
	for due as timer do
		timer()
	end
end

local fn categories()
	return storage["categories:me"]
end

local fn labels(spec)
	local found = {}
	for spec.items as entry do
		if entry.type == "button" then
			found[#found + 1] = entry.label
		end
	end
	return found:concat(", ")
end

-- The headers drawn in a row, top to bottom, with whether they are drawn under it.
local fn headers(key)
	local found = {}
	for build_headers({ key = key }) ?? {} as stack do
		for stack.children as header do
			found[#found + 1] = (stack.justify == astral.Justify.End and "under " or "") .. header.label
		end
	end
	return found:concat(", ")
end

local fn row_height(key)
	local result = patches["^"]({ key = key })
	return result.hidden and 0 or result.props.height
end

local fn open_menu(channel)
	menu_press({ channel_id = channel, title = "Someone" })
	if not view then
		run_timers()
	end
end

assert(menu_options.after == "res://ic_mana_pin", "sits below Discord's own Pin")
assert(menu_options.when({ channel_id = "1" }), "joins the menu of a DM")
assert(not menu_options.when({ channel_id = "1", guild_id = "9" }), "but not the menu of a server's channel")
assert(not menu_options.when({ user_id = "1" }), "nor the menu of a profile")

assert(patches["^"]({ key = "1" }) == nil and build_headers({ key = "1" }) == nil, "draws a row as it is at first")
build_headers({ key = "2" })
assert(#timers == 1, "and arranges the list once")
run_timers()
assert(#order == 1 and order[1] == "none", "an order without pins keeps every row drawn")
assert(headers("1") == "DIRECT_MESSAGES", "without categories only the DM header is added")
assert(row_height("1") == 93 and row_height("2") == 53, "which makes room for itself")

open_menu("3")
assert(view.spec.title == "Someone" and labels(view.spec) == "NEW_CATEGORY", "offers a first category")
view.press("new")
run_timers()
assert(sheet.spec.title == "NEW_CATEGORY" and sheet.spec.items[2].value == "DEFAULT_NAME 1", "suggests a name")
local before = sheet.spec
sheet.handler("name", "  ")
assert(sheet.spec == before, "typing does not redraw the sheet")
sheet.handler("save")
assert(toasts[1] == "ENTER_NAME" and categories() == nil, "asks for a name")
sheet.handler("name", " Friends ")
sheet.handler("color", "red")
sheet.handler("save")
assert(toasts[2] == "ENTER_COLOR" and categories() == nil, "asks for a color")
sheet.handler("#e91e63")
assert(sheet.spec != before and sheet.spec.items[2].value == " Friends ", "a swatch redraws the sheet and keeps the name")
sheet.handler("save")
assert(sheet == nil and categories()[1].name == "Friends" and categories()[1].color == "#e91e63", "saves the category")
assert(#order == 1 and order[1] == "3", "and puts the DM on top")
assert(headers("3") == "Friends" and headers("1") == "DIRECT_MESSAGES", "each section has its header")

open_menu("1")
assert(labels(view.spec) == "PIN_IN Friends, NEW_CATEGORY", "offers the categories there are")
view.press("pin", "pin-1")
rows = { "3", "1", "2", "4" }
listeners.order()
assert(order[1] == "3" and order[2] == "1", "sorts by the latest message")
rows = { "1", "3", "2", "4" }
listeners.order()
assert(order[1] == "1" and order[2] == "3", "and again when that changes")
values.order = "custom"
listeners.order()
assert(order[1] == "3", "a custom order stays as it was pinned")

open_menu("1")
assert(labels(view.spec) == "UNPIN, EDIT_NAMED Friends, MOVE_UP, MOVE_DOWN, NEW_CATEGORY", "a pinned DM can be moved")
assert(view.spec.items[4].disabled and not view.spec.items[3].disabled, "the last one only up")
view.press("up")
assert(order[1] == "1" and view.spec.items[3].disabled, "moves it")
view.actions.closed()

press_header(nil, "toggle pin-1")
assert(categories()[1].collapsed, "a tap on a header collapses its category")
assert(row_height("1") == 40 and row_height("3") == 0, "only its header stays")
assert(patches["^>"]({ key = "3" }).hidden, "its rows are hidden")
press_header(nil, "toggle direct")
assert(storage["collapsed:me"] and row_height("2") == 40 and row_height("4") == 0, "the other DMs collapse too")
press_header(nil, "toggle direct")
press_header(nil, "toggle pin-1")
assert(row_height("1") == 93 and row_height("3") == 53, "and both open again")
local margin = patches["^>"]({ key = "1" }).props.margin
assert(margin[2] == 44 and margin[4] == 1, "the row moves down for the header")

open_settings()
assert(labels(view.spec) == "Friends, NEW_CATEGORY", "the settings list the categories")
view.press("new")
run_timers()
sheet.handler("name", "Empty")
sheet.handler("save")
assert(headers("2") == "Empty, DIRECT_MESSAGES", "an empty category shares the next row")

press_header(nil, "open pin-2")
assert(view.spec.title == "Empty" and view.spec.items[4].disabled, "a held header opens its category")
view.press("up")
assert(headers("1") == "Empty, Friends", "which can be moved")
view.press("toggle")
assert(categories()[1].collapsed, "and collapsed")
view.actions.closed()

press_header(nil, "toggle pin-2")
local fn drag(offset, done)
	press_header(nil, "drag pin-2", { offset = offset, done = done })
end
local fn background()
	return build_headers({ key = "1" })[1].children[1].background
end
assert(background() == nil, "a header is drawn plain")
drag(0, false)
assert(haptics == 1 and background() != nil, "a held header stands out")
drag(80, false)
assert(headers("1") == "Empty, Friends", "stays until the finger crossed most of its neighbour")
drag(90, false)
assert(headers("1") == "Friends" and headers("2") == "Empty, DIRECT_MESSAGES", "and then trades places")
drag(80, false)
assert(headers("1") == "Friends", "without flickering at the edge")
drag(300, false)
assert(headers("2") == "Empty, DIRECT_MESSAGES", "the other DMs stay last")
drag(0, false)
drag(0, true)
assert(headers("1") == "Empty, Friends" and background() == nil, "back up, and let go")

for { "2", "4" } as channel do
	open_menu(channel)
	view.press("pin", "pin-1")
end
assert(headers("4") == "under DIRECT_MESSAGES" and row_height("4") == 93, "headers without a row go under the last one")
open_menu("4")
view.press("unpin")
assert(#order == 3 and headers("4") == "DIRECT_MESSAGES", "unpins a DM")

press_header(nil, "open pin-1")
view.press("edit")
run_timers()
assert(sheet.spec.title == "EDIT_CATEGORY" and sheet.spec.items[2].value == "Friends", "edits a category")
sheet.handler("delete")
assert(#categories() == 1 and order[1] == "none", "deleting it unpins its DMs")
press_header(nil, "open pin-2")
view.press("delete")
assert(#categories() == 0 and view == nil, "deletes from its own sheet too")

on_gateway({ type = astral.DispatchType.MessageCreate, data = { guild_id = "9" } })
assert(#timers == 0, "ignores messages in servers")
on_gateway({ type = astral.DispatchType.MessageCreate, data = {} })
on_gateway({ type = astral.DispatchType.MessageCreate, data = {} })
assert(#timers == 1, "arranges the list once for several new messages")
run_timers()

local shown_rows = rows
rows = {}
listeners.order()
assert(patches["^"]({ key = "1" }) == nil and build_headers({ key = "1" }) == nil, "forgets the layout of a list that is gone")
assert(#timers == 1, "and arranges the list once it is back")
rows = shown_rows
run_timers()
assert(headers(rows[1]) == "DIRECT_MESSAGES", "as before")

storage["categories:other"] = { { id = "pin-1", name = "Work", channels = { "4" }, collapsed = false } }
me = "other"
on_gateway({ type = astral.DispatchType.Ready, data = {} })
run_timers()
assert(storage.account == "other" and headers("4") == "Work", "each account has its own categories")
me = nil
listeners.order()
assert(headers("4") == "Work", "which show before Discord signs in")
