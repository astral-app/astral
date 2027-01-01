local values = {}
local presses = {}
local acts = {}
local inserted = {}
local timers = {}
local focus = {}
local offered = {}
local authors = { ["7"] = { username = "mime" }, ["9"] = { username = "GitHub", webhook = "90" } }
local on_double_press
astral = {
	i18n = { t = |key| -> key },
	MessageAct = { Reply = "reply", Edit = "edit" },
	Event = { MessageDoublePress = "message.double" },
	settings = {
		values = values,
		section = || -> {
			switch = fn(_self, key, _label, default)
				values[key] = default
			end,
		},
		option = |value, label| -> { value = value, label = label },
		choice = fn(key, _label, _options, default)
			values[key] = default
		end,
	},
	time = {
		after = fn(_ms, func)
			timers[#timers + 1] = func
		end,
	},
	events = {
		on = fn(_event, func)
			on_double_press = func
		end,
	},
	messages = {
		act = fn(message, act)
			if not offered[act] then
				return nil, "not_offered"
			end
			acts[#acts + 1] = $"{act} {message}"
			return true
		end,
	},
	discord = {
		message = |_channel, id| -> authors[id] and { author = authors[id], webhook_id = authors[id].webhook },
	},
	ui = {
		on = fn(id, _event, func)
			presses[id] = func
		end,
		focus_composer = fn(is_focused)
			focus[#focus + 1] = is_focused
		end,
		insert_text = fn(text)
			inserted[#inserted + 1] = text
			return true
		end,
	},
}
dofile(arg[1])

local fn double_tap()
	return on_double_press({ message_id = "7" })
end

offered = { edit = true, reply = true }
assert(double_tap() == true and acts[1] == "edit 7", "edits your own message")
assert(#timers == 0, "keeps the keyboard Discord opens by default")

values.edit = false
assert(double_tap() == true and acts[2] == "reply 7", "replies to your own message when editing is off")
values.edit = true

offered = { reply = true }
assert(double_tap() == true and acts[3] == "reply 7", "replies to a message Discord offers no edit for")

values.reply = false
assert(double_tap() == false and #acts == 3, "leaves the double tap to Discord when replying is off")
values.reply = true

offered = {}
assert(double_tap() == false, "leaves the double tap to Discord where neither is possible")

offered = { reply = true }
values.keyboard = false
double_tap()
assert(#timers == 1, "waits for the keyboard to open")
timers[1]()
assert(focus[1] == false, "then puts it away")

local press_name = presses["message.author:"]
assert(press_name({ key = "7", channel_id = "20" }) == true and inserted[1] == "@mime ", "a tap on a name mentions the author")
assert(press_name({ key = "8", channel_id = "20" }) == false, "an unknown message opens the profile as usual")
assert(press_name({ key = "9", channel_id = "20" }) == false and #inserted == 1, "a webhook can't be mentioned")
assert(press_name({ key = "7" }) == false, "a name outside a chat opens the profile as usual")
values.username = "profile"
assert(press_name({ key = "7", channel_id = "20" }) == false and #inserted == 1, "the profile setting leaves names alone")
