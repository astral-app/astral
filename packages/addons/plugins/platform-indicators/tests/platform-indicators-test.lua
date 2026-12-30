local decorator, gateway, relabel
local nodes = {}
local inserts = {}
local values, redraws = {}, {}
local redrawn_channel
local channels = {
	["00000000000000000000:101"] = { id = "101", type = 1, recipient_ids = { "1" } },
	["00000000000000000000:103"] = { id = "103", type = 3, recipient_ids = { "1", "2" } },
	["00000000000000000000:104"] = { id = "104", type = 1, recipients = { { id = "2" } } },
}
astral = {
	cache = {
		lru = fn()
			local entries = {}
			return {
				get = |_, key| -> entries[key],
				has = |_, key| -> entries[key] != nil,
				set = fn(_, key, value)
					entries[key] = value
				end,
				delete = fn(_, key)
					entries[key] = nil
				end,
			}
		end,
	},
	discord = {
		stored = fn(store, key)
			assert(store == "channels")
			return channels[key]
		end,
	},
	i18n = {
		t = fn(key, vars)
			if key == "ONLINE_ON" then
				return $"Online on {vars.platforms}"
			end
			return key
		end,
	},
	settings = {
		values = values,
		section = fn()
			return {
				switch = fn(_, key, _, default)
					values[key] = default
				end,
			}
		end,
		on_change = fn() end,
	},
	time = {
		after = fn(_, func)
			func()
		end,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	ui = {
		decorate = fn(_, func)
			decorator = func
		end,
		relabel = fn(_, func)
			relabel = func
		end,
		insert = fn(selector, func)
			inserts[#inserts + 1] = { selector = selector, build = func }
		end,
		node = |id| -> nodes[id],
		refresh = fn(target)
			redrawn_channel = target?.channel
			redraws[#redraws + 1] = target?.user or target?.channel or "everything"
		end,
	},
	Event = { Gateway = "gateway" },
	Target = { MessageAuthor = "message.author", ProfileName = "profile.name" },
	PatchNodeType = { Text = "text", View = "view" },
	InsertNodeType = { Image = "image", View = "view" },
	Align = { Center = "center" },
}
astral.Pill = fn(text, options)
	return {
		text = text,
		icon = options?.icon,
		tint = options?.tint,
	}
end

-- A row, its text column, the line with the name and the time, the name's own row, and what holds the name.
nodes = {
	{ type = astral.PatchNodeType.View, identifier = "dm.row:101" },
	{ type = astral.PatchNodeType.View, parent = 1 },
	{ type = astral.PatchNodeType.View, parent = 2 },
	{ type = astral.PatchNodeType.View, parent = 3 },
	{ type = astral.PatchNodeType.View, parent = 4 },
	{ type = astral.PatchNodeType.Text, parent = 3 },
}
local SHORT_NAME_ROW, NAME_ROW, NAME_BOX, NAME = 3, 4, 5, 6

dofile(arg[1])

local ONLINE, IDLE, DND = 0xFF23A55A, 0xFFF0B232, 0xFFF23F43

local fn insert_at(id, path)
	for _, insert in ipairs(inserts) do
		if insert.selector.id == id and (path == nil or insert.selector.path == path) then
			return insert
		end
	end
	error($"nothing is inserted at {id} {path}")
end

local fn drawn(pills)
	local names = {}
	for index, pill in ipairs(pills) do
		names[index] = $"{pill.text} {pill.icon} {pill.tint}"
	end
	return table.concat(names, ", ")
end

assert(#inserts == 8)
assert(decorator({ user_id = "1" }) == nil)
gateway({
	type = astral.DispatchType.Ready,
	data = {
		user = { id = "9" },
		sessions = { { client_info = { client = "mobile" }, status = "idle" } },
	},
})
gateway({
	type = astral.DispatchType.ReadySupplemental,
	data = {
		merged_presences = {
			friends = { { user_id = "1", client_status = { desktop = "online", web = "dnd" } } },
			guilds = { { { user_id = "2", client_status = { vr = "idle", mobile = "offline" } } } },
		},
	},
})
assert(drawn(decorator({ user_id = "1" })) == $"PLATFORM_DESKTOP assets/desktop.png {ONLINE}, PLATFORM_WEB assets/web.png {DND}")
assert(drawn(decorator({ user_id = "2" })) == $"PLATFORM_VR assets/vr.png {IDLE}")
assert(drawn(decorator({ user_id = "9" })) == $"PLATFORM_MOBILE assets/mobile.png {IDLE}")
gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "1" }, client_status = { mobile = "online" } } })
assert(drawn(decorator({ user_id = "1" })) == $"PLATFORM_MOBILE assets/mobile.png {ONLINE}")
assert(table.concat(redraws, " ") == "everything everything 1")
for index = 1, 20 do
	gateway({
		type = astral.DispatchType.PresenceUpdate,
		data = { user = { id = "1" }, client_status = { mobile = "online" }, activities = { { name = $"song {index}" } } },
	})
end
assert(#redraws == 3, "a song change redraws nobody")
gateway({ type = astral.DispatchType.SessionsReplace, data = { { client_info = { client = "mobile" }, status = "idle" } } })
assert(#redraws == 3, "the same own sessions redraw nobody")
gateway({ type = astral.DispatchType.SessionsReplace, data = { { client_info = { client = "mobile" }, status = "dnd" } } })
assert(#redraws == 4 and redraws[4] == "9")
local members = {
	insert_at("channel.details.member:", ">+>"),
	insert_at("channel.details.member:", ">>>>+>"),
	insert_at("channel.details.member:", ">>>>>+>"),
}
for _, insert in ipairs(members) do
	local member = insert.build({ key = "1" })
	assert(member.row and #member.children == 1, "the icons sit side by side in one row")
	assert(member.children[1].icon == "assets/mobile.png" and member.children[1].color == ONLINE)
	assert(insert.build({ key = "nobody" }) == nil)
end
local rows = { insert_at("dm.row:", ">+>>"), insert_at("dm.row:", "^") }
assert(rows[2].selector.nearest.type == astral.PatchNodeType.Text)
local fn row_at(node)
	return {
		build = fn(target)
			local icons = rows[1].build({ key = target.key, node = node })
			local other = rows[2].build({ key = target.key, node = node })
			assert((icons == nil) == (other == nil), "a place is right whichever way it was found")
			return icons
		end,
	}
end
local dm_row, dm_header = row_at(NAME_ROW), insert_at("chat.timeline:")
assert(row_at(SHORT_NAME_ROW).build({ key = "101" }) != nil, "a row without a preview shows them too")
assert(row_at(NAME_BOX).build({ key = "101" }) == nil, "the icons stay out of the box around the name of the open direct message")
assert(row_at(NAME).build({ key = "101" }) == nil)
assert(insert_at("chat.timeline:", "^^^^>>>+>+>+>").build({ key = "0:101" }) != nil, "the chat Discord starts with shows them too")
assert(dm_row.build({ key = "101" }).children[1].icon == "assets/mobile.png")
local before = #redraws
for _ = 1, 3 do
	assert(dm_header.build({ key = "0:101" }).children[1].icon == "assets/mobile.png")
	assert(dm_header.build({ key = "0:104" }).children[1].icon == "assets/vr.png", "each open chat shows its own user")
	assert(dm_header.build({ key = "9:103" }) == nil)
end
assert(#redraws == before, "drawing a header draws nothing again")
assert(dm_row.build({ key = "103" }) == nil, "a group shows nobody's platforms")
assert(dm_row.build({ key = "102" }) == nil)
channels["00000000000000000000:102"] = { id = "102", type = 1, recipient_ids = { "2" } }
assert(dm_row.build({ key = "102" }).children[1].icon == "assets/vr.png", "a new direct message is found once Discord stored it")
gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "2" }, client_status = { web = "online" } } })
assert(redraws[#redraws] == "2" and redrawn_channel == "102", "the direct message row is drawn again by its channel")
assert(dm_row.build({ key = "102" }).children[1].icon == "assets/web.png")

before = #redraws
local member_list = {
	type = "GUILD_MEMBER_LIST_UPDATE",
	data = {
		ops = {
			{
				op = "SYNC",
				items = {
					{ group = { id = "online", count = 2 } },
					{ member = { user = { id = "20" }, presence = { client_status = { desktop = "idle", web = "idle" } } } },
					{ member = { user = { id = "21" } } },
				},
			},
			{ op = "UPDATE", item = { member = { user = { id = "22" }, presence = { client_status = { mobile = "dnd" } } } } },
			{ op = "DELETE", index = 4 },
		},
	},
}
gateway(member_list)
assert(#members[1].build({ key = "20" }).children == 2, "a member list brings the platforms of its members")
assert(members[2].build({ key = "22" }).children[1].color == DND)
assert(members[1].build({ key = "21" }) == nil)
assert(table.concat(redraws, " ", before + 1) == "20 22")
gateway(member_list)
assert(#redraws == before + 2, "the same member list redraws nobody")
local many = {}
for index = 1, 17 do
	many[index] = {
		member = { user = { id = $"3{index}" }, presence = { client_status = { web = "online" } } },
	}
end
gateway({ type = "GUILD_MEMBER_LIST_UPDATE", data = { ops = { { op = "SYNC", items = many } } } })
assert(#redraws == before + 3 and redraws[#redraws] == "everything", "many changed members redraw everything once")
gateway({
	type = astral.DispatchType.SessionsReplace,
	data = {
		{ client_info = { client = "mobile" }, status = "online" },
		{ client_info = { client = "mobile" }, status = "dnd" },
	},
})
assert(members[1].build({ key = "9" }).children[1].color == ONLINE, "an online session wins over another on the same platform")
local profile = insert_at("Avatar")
assert(profile.build({}) == nil)
relabel({ user_id = "1" })
assert(profile.build({}).children[1].icon == "assets/mobile.png")
values.messages = false
assert(decorator({ user_id = "1" }) == nil)
values.memberList = false
for _, insert in ipairs(members) do
	assert(insert.build({ key = "1" }) == nil)
end
assert(dm_row.build({ key = "101" }) != nil, "direct messages have their own switch")
values.directMessages = false
assert(dm_row.build({ key = "101" }) == nil and dm_header.build({ key = "0:101" }) == nil)
assert(values.colorMobileIndicator == false)
assert(gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "5" }, client_status = { mobile = "idle" } } }) == nil)
values.colorMobileIndicator = true
local colored = gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "5" }, status = "idle", client_status = { mobile = "idle" } } })
assert(colored.client_status.mobile == "online" and colored.status == "idle")
assert(gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "6" }, client_status = { mobile = "dnd", desktop = "online" } } }) == nil)
local merged = gateway({ type = astral.DispatchType.ReadySupplemental, data = { merged_presences = { friends = { { user_id = "7", client_status = { mobile = "dnd" } } }, guilds = {} } } })
assert(merged.merged_presences.friends[1].client_status.mobile == "online")
values.colorMobileIndicator = false
print("platform-indicators ok")
