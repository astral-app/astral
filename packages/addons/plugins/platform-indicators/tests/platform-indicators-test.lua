local decorator, gateway, relabel
local inserts = {}
local values, redraws = {}, {}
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
		refresh = fn(target)
			redraws[#redraws + 1] = target?.user or "everything"
		end,
	},
	Event = { Gateway = "gateway" },
	Shape = { Text = "text" },
	Target = { MessageAuthor = "message.author", ProfileName = "profile.name" },
	InsertNodeType = { Image = "image", View = "view" },
	Align = { Center = "center" },
}
astral.Pill = fn(text, options)
	return {
		text = text,
		icon = options?.icon,
		tint = options?.tint,
		shaped = fn(self, shape)
			self.shape = shape
			return self
		end,
	}
end
dofile(arg[1])

assert(#inserts == 2)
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
local pill = decorator({ user_id = "1" })
assert(pill.text == "• PLATFORM_DESKTOPLIST_SEPARATORPLATFORM_WEB" and pill.shape == "text")
assert(decorator({ user_id = "2" }).text == "• PLATFORM_VR")
assert(decorator({ user_id = "9" }).text == "• PLATFORM_MOBILE")
gateway({ type = astral.DispatchType.PresenceUpdate, data = { user = { id = "1" }, client_status = { mobile = "online" } } })
assert(decorator({ user_id = "1" }).text == "• PLATFORM_MOBILE")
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
local member = inserts[2].build({ key = "1" })
assert(#member == 1 and member[1].icon == "assets/mobile.png" and member[1].color == 0xFF23A55A)
assert(inserts[2].build({ key = "nobody" }) == nil)
local profile = inserts[1]
assert(profile.selector.id == "Avatar" and profile.build({}) == nil)
relabel({ user_id = "1" })
assert(profile.build({}).children[1].icon == "assets/mobile.png")
values.messages = false
assert(decorator({ user_id = "1" }) == nil)
values.memberList = false
assert(inserts[2].build({ key = "1" }) == nil)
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
