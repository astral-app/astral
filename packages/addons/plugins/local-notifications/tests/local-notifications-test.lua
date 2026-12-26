local handlers, gateway, notified, alive = {}, nil, {}, nil
local pushed, mode, posted, answered = true, "automatic", nil, nil
local span, timers, cancelled = nil, {}, {}
local noticed, dismissed
astral = {
	i18n = {
		date = |milliseconds| -> $"date {milliseconds}",
		t = fn(key, values)
			local strings = { ATTACHMENT = "Sent an attachment", NEW_MESSAGE = "Sent a message", SOMEONE = "Someone" }
			return key == "AUTHOR_IN_SERVER" and $"{values.author} in {values.server}" or strings[key] or key
		end,
	},
	log = fn() end,
	settings = {
		get = fn(key, fallback)
			if key == "mode" then
				return mode
			end
			if key == "keep_alive_for" then
				return span or fallback
			end
			return fallback
		end,
		option = |value| -> value,
		section = fn()
			return { switch = fn() end, choice = fn() end }
		end,
	},
	flags = { any = |bits, flag| -> ((bits or 0) & flag) != 0 },
	discord = {
		me = || -> "me",
		image_url = |_, user, options| -> $"https://cdn.discordapp.com/avatars/{user.id}/{user.avatar}.{options.format}?size=128",
		guild = || -> { name = "Cave", roles = { r1 = { name = "mods" }, ["77"] = { name = "helpers" } } },
		member = |_, id| -> id == "me" and { roles = { "r1" } } or nil,
		muted = |channel| -> channel == "quiet",
		ignored = |user| -> user == "ignored",
		relationship = |user| -> user == "blocked" and "blocked" or nil,
		stored = |_, key| -> key == "g:55" and { name = "general" } or nil,
		request = fn(options, done)
			posted, answered = options, done
		end,
	},
	background = {
		keep_alive = fn(on)
			alive = on
			return true
		end,
		push_registered = || -> pushed,
	},
	time = {
		after = fn(delay, callback)
			timers[#timers + 1] = { delay = delay, callback = callback }
			return #timers
		end,
		cancel = fn(timer)
			cancelled[timer] = true
		end,
	},
	ui = {
		notify = fn(title, body, options)
			notified[#notified + 1] = $"{title}: {body}"
			noticed = options
		end,
		dismiss_notifications = fn(options)
			dismissed = options
		end,
	},
	events = {
		on = fn(event, func)
			if event == "gateway" then
				gateway = func
			else
				handlers[event] = func
			end
		end,
	},
}
dofile(arg[1])
handlers["app.background"]()
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "0", author = { id = "a", username = "ann" }, content = "pushed" } })
assert(#notified == 0 and alive == nil)
handlers["app.foreground"]()
pushed = false
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "1", author = { id = "a", username = "ann" }, content = "hi" } })
assert(#notified == 0)
handlers["app.background"]()
assert(alive == true and timers[1].delay == 30 * 60000)
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "2", author = { id = "a", username = "ann" }, content = "dm" } })
gateway({
	type = astral.DispatchType.MessageCreate,
	data = {
		id = "3",
		guild_id = "g",
		author = { id = "b", global_name = "Bo" },
		content = "hey",
		mentions = { { id = "me" } },
	},
})
gateway({
	type = astral.DispatchType.MessageCreate,
	data = { id = "4", guild_id = "g", author = { id = "b" }, content = "noise", mentions = {} },
})
gateway({ type = astral.DispatchType.MessageCreate, data = { id = "5", author = { id = "me" }, content = "mine" } })
assert(#notified == 2 and notified[1] == "ann: dm" and notified[2] == "Bo in Cave: hey")
assert(noticed.id == "3" and noticed.image == nil)
gateway({
	type = astral.DispatchType.MessageCreate,
	data = { id = "6", channel_id = "dm", author = { id = "a", username = "ann", avatar = "face" }, content = "look" },
})
assert(noticed.id == "6" and noticed.group == "dm")
assert(noticed.image == "https://cdn.discordapp.com/avatars/a/face.png?size=128")
gateway({ type = astral.DispatchType.MessageAck, data = { channel_id = "dm", message_id = "5", manual = true } })
assert(dismissed == nil)
gateway({ type = astral.DispatchType.MessageAck, data = { channel_id = "dm", message_id = "6" } })
assert(dismissed.group == "dm")
gateway({ type = astral.DispatchType.MessageDelete, data = { id = "2", channel_id = "dm" } })
assert(dismissed.id == "2")
handlers["app.foreground"]()
assert(alive == false and cancelled[1])
handlers["app.background"]()
timers[2].callback()
assert(alive == false)
handlers["app.foreground"]()
span = "off"
alive = nil
handlers["app.background"]()
assert(alive == nil)
handlers["app.foreground"]()
span = "always"
handlers["app.background"]()
assert(alive == true and #timers == 2)
handlers["app.foreground"]()
mode = "always"
pushed = true
handlers["app.background"]()
assert(alive == true)
handlers["notification.reply"]({ channel_id = "c", message_id = "2", text = "thanks" })
assert(posted.method == "POST" and posted.path == "/channels/c/messages" and posted.body.content == "thanks")
assert(posted.body.message_reference.message_id == "2")

answered({ ok = true, status = 200 })
local before = #notified
answered({ ok = false, status = 403 })
assert(#notified == before + 1 and notified[#notified] == "REPLY_FAILED: thanks", "a reply that did not go out says so")

local fn shown_for(fields)
	local count = #notified
	local data = { id = "9", guild_id = "g", channel_id = "loud", author = { id = "b", username = "bo" }, content = "hey", mentions = {} }
	for key, value in pairs(fields) do
		data[key] = value
	end
	gateway({ type = astral.DispatchType.MessageCreate, data = data })
	return #notified > count and notified[#notified] or nil
end

local me = { { id = "me", username = "me" } }
assert(shown_for({ mentions = me }) == "bo in Cave: hey")
assert(shown_for({ mentions = me, channel_id = "quiet" }) == nil, "muted chats stay silent")
assert(shown_for({ mentions = me, author = { id = "blocked", username = "x" } }) == nil, "blocked people stay silent")
assert(shown_for({ mentions = me, author = { id = "ignored", username = "x" } }) == nil, "ignored people stay silent")
assert(shown_for({ mention_roles = { "r1" } }) == "bo in Cave: hey", "a ping of one of your roles arrives")
assert(shown_for({ mention_roles = { "r2" } }) == nil, "other roles stay silent")
assert(shown_for({ mentions = me, member = { nick = "Boss" } }) == "Boss in Cave: hey", "the server nickname is used")

local coded = shown_for({
	mentions = { { id = "me" }, { id = "123", username = "ann", global_name = "Ann" } },
	content = "<@123> and <@456>, <@&77> <@&78> see <#55> <#56> <:wave:99> <a:dance:98> </ban:97> <t:5:R>",
})
assert(
	coded == "bo in Cave: @Ann and @Someone, @helpers @A_ROLE see #general #A_CHANNEL :wave: :dance: /ban date 5000",
	coded
)
local long = shown_for({ mentions = me, content = string.rep("猫", 300) })
assert(utf8.len(long) == #"bo in Cave: " + 180, "long text is cut between characters")
print("local-notifications ok")
assert(shown_for({ mentions = me, flags = 4096 }) == nil, "silent messages stay silent")
gateway({ type = astral.DispatchType.SessionsReplace, data = { { session_id = "a", status = "online" }, { session_id = "all", status = "dnd" } } })
assert(shown_for({ mentions = me }) == nil, "nothing in Do Not Disturb")
gateway({ type = astral.DispatchType.SessionsReplace, data = { { session_id = "all", status = "idle" } } })
assert(shown_for({ mentions = me }), "back out of Do Not Disturb")
