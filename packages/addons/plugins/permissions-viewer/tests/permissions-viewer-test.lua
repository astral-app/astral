local VIEW, SEND, BAN, UNUSED = 1024, 2048, 4, 1 << 60
local settings = { permissionsSortOrder = "highest" }
local menu, open, view, state, handlers, copied, toast, composer_channel
local tables = {}

local build = setmetatable({}, {
	__index = |_, kind| -> |first, second, third| -> {
		kind = kind,
		first = first,
		second = second,
		third = third,
	},
})

local guild = {
	id = "100",
	name = "Server",
	owner_id = "1",
	roles = {
		["100"] = { id = "100", name = "@everyone", position = 0, permissions = tostring(VIEW) },
		["201"] = {
			id = "201",
			name = "Mods",
			position = 2,
			permissions = tostring(VIEW | BAN),
			colors = { primary_color = 0x112233 },
		},
		["202"] = { id = "202", name = "Members", position = 1, permissions = tostring(VIEW | SEND) },
		["203"] = { id = "203", name = "Helpers", position = 1, permissions = "0" },
	},
}
local members = {
	["1"] = { roles = {}, nick = "" },
	["2"] = { roles = { "202", "201" }, nick = "Nick" },
}
local users = { ["1"] = { username = "owner" }, ["2"] = { username = "two" } }

astral = {
	i18n = { t = |key, values| -> values and $"{key} {values.name}" or key },
	Permission = setmetatable({ VIEW_CHANNEL = VIEW, SEND_MESSAGES = SEND, BAN_MEMBERS = BAN }, {
		__index = || -> UNUSED,
	}),
	SheetColor = { Muted = "muted", Positive = "positive", Danger = "danger" },
	settings = {
		values = settings,
		option = |value, label| -> { value = value, label = label },
		choice = fn(key, _title, options, default)
			assert(key == "permissionsSortOrder" and default == "highest" and #options == 2)
		end,
	},
	discord = {
		guild = |id| -> id == guild.id and guild or nil,
		member = |guild_id, id| -> guild_id == guild.id and members[id] or nil,
		user = |id| -> users[id],
		channel_guild = |id| -> id == "300" and guild.id or nil,
		stored = |name, key| -> tables[name]?[key],
	},
	ui = {
		build = build,
		composer_channel = || -> composer_channel,
		copy = fn(text)
			copied = text
		end,
		toast = fn(_title, message)
			toast = message
		end,
		mount = fn(draw, initial, given)
			view, state, handlers = draw, initial, given
		end,
		menu_action = fn(_title, callback, options)
			open, menu = callback, options
		end,
	},
}

dofile(arg[1])

local fn press(name, value)
	local changes = handlers[name](state, nil, value)
	for key, changed in pairs(changes or {}) do
		state[key] = changed
	end
end

-- What a sheet shows, one string for each row.
local fn shown()
	local lines = {}
	for view(state).items as item do
		if item.kind == "row" then
			local sign = item.second[1]
			local mark = sign.kind == "icon" and sign.first or tostring(sign.second.color)
			lines[#lines + 1] = $"{mark} {item.second[2].first}"
		elseif item.kind == "column" then
			lines[#lines + 1] = $"{item.second[1].first} < {item.second[2].first}"
		else
			lines[#lines + 1] = item.first
		end
	end
	return lines
end

local fn expect(...)
	local lines, expected = shown(), { ... }
	assert(
		table.concat(lines, "\n") == table.concat(expected, "\n"),
		$"got:\n{table.concat(lines, "\n")}"
	)
end

assert(table.concat(menu.menus, " ") == "server channel user")

-- A server lists its roles from the top; the same position falls back to the older role.
assert(menu.when({ guild_id = "100" }))
open({ guild_id = "100" })
assert(view(state).title == "TITLE Server")
expect($"{0xFF112233} Mods", "muted Members", "muted Helpers", "muted @everyone")

-- A role says what it allows and what it does not.
press("open", "1")
local lines = shown()
assert(lines[1] == "BACK" and lines[2] == "Mods" and lines[#lines] == "COPY_ID")
assert(table.contains(lines, "circle_check VIEW_CHANNEL"))
assert(table.contains(lines, "circle_check BAN_MEMBERS"))
assert(table.contains(lines, "circle_x SEND_MESSAGES"))
press("copy", "201")
assert(copied == "201" and toast == "ID_COPIED")
press("back")
assert(shown()[1] == $"{0xFF112233} Mods")

-- No row may be held: a sheet with one would lose Discord's own look.
for view(state).items as item do
	assert(item.long_action == nil)
end

-- A channel lists its exceptions, roles before people, and only what they change.
tables.channels = {
	["100:300"] = {
		name = "general",
		type = 0,
		permission_overwrites = {
			{ id = "2", type = 1, allow = tostring(SEND), deny = "0" },
			{ id = "100", type = 0, allow = "0", deny = tostring(VIEW) },
			{ id = "201", type = 0, allow = tostring(VIEW), deny = tostring(SEND) },
			{ id = "999", type = 0, allow = "0", deny = "0" },
			{ id = "9", type = 1, allow = "0", deny = "0" },
		},
	},
	["100:301"] = { name = "thread", type = 11, parent_id = "300" },
	["100:302"] = { name = "empty", type = 0 },
}
open({ guild_id = "100", channel_id = "300" })
assert(view(state).title == "TITLE general")
expect(
	$"{0xFF112233} Mods",
	"muted @everyone",
	"muted UNKNOWN_ROLE",
	"muted two",
	"muted UNKNOWN_USER"
)
press("open", "1")
expect("BACK", "Mods", "circle_check VIEW_CHANNEL", "circle_x SEND_MESSAGES", "COPY_ID")
press("open", "3")
expect("BACK", "UNKNOWN_ROLE", "NO_PERMISSIONS", "COPY_ID")

-- A thread has the exceptions of its channel.
open({ guild_id = "100", channel_id = "301" })
assert(view(state).title == "TITLE thread")
assert(#shown() == 5)

-- A channel without exceptions says so, and older Discord keeps them in a table of their own.
open({ guild_id = "100", channel_id = "302" })
expect("NO_PERMISSIONS")
tables.channel_overwrites = {
	["100:302"] = { { id = "202", type = "0", allow = tostring(VIEW), deny = "0" } },
}
open({ guild_id = "100", channel_id = "302" })
expect("muted Members")

-- A profile uses the server of the open chat, and has no row outside of one.
assert(not menu.when({ user_id = "2" }))
composer_channel = "400"
assert(not menu.when({ user_id = "2" }))
composer_channel = "300"
assert(menu.when({ user_id = "2" }))
assert(not menu.when({ user_id = "3" }))
open({ user_id = "2" })
assert(view(state).title == "TITLE Nick")
expect(
	"ROLES",
	$"{0xFF112233} Mods",
	"muted Members",
	"muted @everyone",
	"PERMISSIONS",
	"VIEW_CHANNEL < ● Mods",
	"BAN_MEMBERS < ● Mods",
	"SEND_MESSAGES < ● Members"
)
settings.permissionsSortOrder = "lowest"
open({ user_id = "2" })
assert(table.contains(shown(), "VIEW_CHANNEL < ● @everyone"))

-- The owner has every permission, and a nickname that is empty is none.
open({ user_id = "1" })
assert(view(state).title == "TITLE owner")
local owned = shown()
assert(owned[3] == "muted OWNER")
assert(table.contains(owned, "ADMINISTRATOR < ● OWNER"))
press("open", "2")
assert(not table.contains(shown(), "circle_x VIEW_CHANNEL"))

-- What Discord has not loaded is said, not shown empty.
toast = nil
open({ guild_id = "101" })
assert(toast == "UNAVAILABLE")
toast = nil
open({ user_id = "3" })
assert(toast == "UNAVAILABLE")

print("permissions viewer ok")
