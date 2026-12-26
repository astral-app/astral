local gateway, insert, press
local now = 1000
local values = {}
local tooltip, opened
local timers, refreshed = {}, {}
astral = {
	log = fn() end,
	InsertNodeType = { View = "view", Text = "text", Image = "image" },
	i18n = {
		t = |key| -> ({ TYPING_TWO = "{a} and {b} are typing..." })[key] or key,
	},
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		option = |value, title| -> { value = value, title = title },
		section = fn()
			return { switch = fn() end, choice = fn() end }
		end,
		on_change = fn() end,
	},
	time = {
		now_ms = || -> now,
		after = fn(delay, func)
			timers[#timers + 1] = { at = now + delay, func = func }
			return #timers
		end,
		cancel = fn() end,
	},
	events = {
		on = fn(_, func)
			gateway = func
		end,
	},
	discord = {
		me = || -> "me",
		avatar_url = fn(user, options)
			local cdn, format = "https://cdn.discordapp.com", options.format or "webp"
			local member = options.guild and astral.discord.member(options.guild, user.id)
			if member?.avatar then
				return $"{cdn}/guilds/{options.guild}/users/{user.id}/avatars/{member.avatar}.{format}?size={options.size}"
			end
			if user.avatar then
				return $"{cdn}/avatars/{user.id}/{user.avatar}.{format}?size={options.size}"
			end
			return $"{cdn}/embed/avatars/{((math.tointeger(tonumber(user.id)) or 0) >> 22) % 6}.png"
		end,
		relationship = |id| -> id == "blocked" and "blocked" or nil,
		ignored = |id| -> id == "ignored",
		muted = |channel| -> channel == "muted",
		user = |id| -> { id = id, username = id, avatar = id == "a" and "hash" or nil },
		member = |guild, id| -> (guild == "g" and id == "b") and { nick = "bee" } or nil,
		channel_guild = |channel| -> channel == "c1" and "g" or nil,
	},
	ui = {
		insert = fn(_, func, on_press)
			insert, press = func, on_press
		end,
		refresh = fn(target)
			refreshed[target?.channel or "all"] = true
		end,
		tooltip = fn(text)
			tooltip = text
		end,
		open = fn(url)
			opened = url
		end,
	},
}
dofile(arg[1])

local fn texts(node, found)
	found = found or {}
	for _, child in ipairs(node.children or {}) do
		if child.type == astral.InsertNodeType.Text then
			found[#found + 1] = child.text
		end
		texts(child, found)
	end
	return found
end

local fn joined(node)
	return table.concat(texts(node))
end

for _, typing in ipairs({
	{ "c1", "a" },
	{ "c1", "b" },
	{ "c2", "me" },
	{ "c3", "blocked" },
	{ "c4", "ignored" },
	{ "muted", "a" },
}) do
	gateway({ type = astral.DispatchType.TypingStart, data = { channel_id = typing[1], user_id = typing[2] } })
end

assert(refreshed.c1 and not (refreshed.c2 or refreshed.c3 or refreshed.c4 or refreshed.muted), "only a change that shows redraws")
refreshed.c1 = nil
gateway({ type = astral.DispatchType.TypingStart, data = { channel_id = "c1", user_id = "a" } })
gateway({ type = astral.DispatchType.MessageCreate, data = { channel_id = "c1", author = { id = "quiet" } } })
assert(not refreshed.c1, "someone who keeps typing, or writes without typing, changes nothing")

local both = insert({ key = "c1" })
assert(
	#both.children == 3
		and both.children[1].type == astral.InsertNodeType.Image
		and both.children[1].icon:find("/avatars/a/hash")
		and both.children[1].action == "profile1"
)
assert(both.children[2].icon:find("/embed/avatars/") and joined(both) == "•••")
local dots = both.children[3]
assert(dots.action == "typing" and dots.label == "a and bee are typing...")
assert(dots.children[1].pulse and dots.children[2].pulse_delay == 200)
assert(insert({ key = "c2" }) == nil and insert({ key = "c3" }) == nil and insert({ key = "c4" }) == nil)
assert(insert({ key = "muted" }) == nil)

values.appearance = "dots"
assert(#insert({ key = "c1" }).children[1].children == 4 and joined(insert({ key = "c1" })) == "•••2")
values.appearance = "avatars"
assert(#texts(insert({ key = "c1" })) == 0)

values.blocked, values.ignored, values.muted = true, true, true
assert(insert({ key = "c3" }) and insert({ key = "c4" }) and insert({ key = "muted" }))
values.current = false
assert(insert({ key = "c1", channel_id = "c1" }) == nil)

press({ key = "c1" }, "typing")
assert(tooltip == "a and bee are typing...")
press({ key = "c1" }, "profile2")
assert(opened == "discord://-/users/b")

gateway({ type = astral.DispatchType.MessageCreate, data = { channel_id = "c1", author = { id = "a" } } })
values.appearance = "dots"
assert(joined(insert({ key = "c1" })) == "•••")
now += 11000
assert(insert({ key = "c1" }) == nil)

local fn pass(time)
	now += time
	for index, timer in ipairs(timers) do
		if timer.at <= now then
			table.remove(timers, index)
			timer.func()
			break
		end
	end
end

pass(0)
assert(#timers == 0, "no timer runs while nobody types")
gateway({ type = astral.DispatchType.TypingStart, data = { channel_id = "quiet", user_id = "a" } })
for _ = 1, 4 do
	pass(3000)
	gateway({ type = astral.DispatchType.TypingStart, data = { channel_id = "busy", user_id = "b" } })
	refreshed.busy = nil
end
assert(refreshed.quiet and not refreshed.all, "a busy channel does not keep the dots of a quiet one")
assert(insert({ key = "quiet" }) == nil and insert({ key = "busy" }))
print("channel-typing-indicators ok")
