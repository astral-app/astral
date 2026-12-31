local values = {}
local listeners = {}
local handlers = {}
local timers = {}
local missing = {}
local presses = {}
local opened = {}
local refreshes = 0
local channel = "20"
local user = { id = "1", avatar = "a" }
local selector, build, pressed
local fn later(task)
	timers[#timers + 1] = || -> assert(coroutine.resume(task))
end
local fn start(func, ...)
	coroutine.wrap(func)(...)
end
local fn wait_for(check)
	local task = coroutine.running()
	for _ = 1, 1 do
		local found = check()
		if found then
			return found
		end
		later(task)
		coroutine.yield()
	end
	return check()
end
astral = {
	async = start,
	InsertNodeType = { View = "view", Image = "image" },
	InsertPosition = { Start = "start" },
	Event = { SheetChange = "sheet.change", ComposerChange = "composer.change", Gateway = "gateway" },
	DispatchType = { Ready = "ready", SessionsReplace = "sessions" },
	i18n = { t = |key| -> key },
	settings = {
		values = values,
		option = |value, label| -> { value = value, label = label },
		choice = fn(key, _label, _options, default)
			values[key] = default
		end,
		switch = fn(key, _label, default)
			values[key] = default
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
		on = fn(event, func)
			handlers[event] = func
		end,
	},
	discord = {
		me = || -> user and user.id,
		user = || -> user,
		channel_guild = |id| -> id == "20" and "30" or nil,
		avatar_url = |found, options| -> $"{found.avatar}/{options.guild or "account"}",
	},
	ui = {
		wait_for = wait_for,
		insert = fn(target, func, on_press)
			selector, build, pressed = target, func, on_press
		end,
		composer_channel = || -> channel,
		refresh = fn()
			refreshes += 1
		end,
		open = fn(url)
			opened[#opened + 1] = url
		end,
		open_channel = fn(id)
			opened[#opened + 1] = id
		end,
		press = fn(id, options)
			presses[#presses + 1] = id
			if id == "nav.back" then
				channel = nil
			end
			if id == "you.status_large_circle" then
				assert(options.after == 2, "presses the name beside the status bubble")
			end
			return not missing[id]
		end,
	},
}
dofile(arg[1])

local INPUT <const> = { key = "" }

local fn run_timers()
	local due = timers
	timers = {}
	for due as timer do
		timer()
	end
end

local fn sessions(list)
	handlers.gateway({ type = astral.DispatchType.SessionsReplace, data = list })
end

assert(selector.id == "composer" and selector.path == "^^^", "sits in the row of the chat input")
assert(build({ key = ".attachments" }) == nil, "skips the buttons whose ids start like the input's")

local node = build(INPUT)
assert(node.position == astral.InsertPosition.Start and node.label == "YOUR_AVATAR", "goes before the text, with a label")
assert(#node.children == 1 and node.children[1].icon == "a/30", "draws the server avatar")
channel = "21"
assert(build(INPUT).children[1].icon == "a/account", "draws the account avatar in a direct message")
channel = "20"

user.avatar_decoration_data = { asset = "deco" }
assert(build(INPUT).children[2].icon:find("/deco.png", 1, true), "draws the avatar decoration")
user.avatar_decoration_data = nil

values.status = true
assert(#build(INPUT).children == 1, "shows no status before Discord sent one")
sessions({ { session_id = "x", status = "online" }, { session_id = "all", status = "idle" } })
assert(refreshes == 1, "redraws for a new status")
assert(build(INPUT).children[2].children[1].icon == "res://rn_status_idle", "shows the status of all sessions together")
sessions({ { session_id = "all", status = "idle" } })
assert(refreshes == 1, "keeps the drawing when the status stays")
sessions({ { status = "online", activities = { { type = 1 } } } })
assert(build(INPUT).children[2].children[1].icon == "res://rn_status_streaming", "shows streaming")
handlers.gateway({ type = astral.DispatchType.Ready, data = { sessions = { { status = "dnd" } } } })
assert(build(INPUT).children[2].children[1].icon == "res://rn_status_dnd", "reads the status Discord starts with")
values.status = false
assert(#build(INPUT).children == 1, "hides the status when the switch is off")

handlers["composer.change"]({ text = "h" })
assert(build(INPUT) != nil, "stays while typing by default")
values.collapse = true
assert(build(INPUT) == nil, "collapses while typing")
local before = refreshes
handlers["composer.change"]({ text = "hi" })
assert(refreshes == before, "redraws only when the input starts or stops being empty")
handlers["composer.change"]({ text = "" })
assert(refreshes == before + 1 and build(INPUT) != nil, "comes back once the input is empty")

pressed(INPUT, "press")
assert(opened[1] == "discord://-/users/1", "a tap opens your profile")

local fn open_picker()
	presses = {}
	missing = { you_bar_profile_button = true }
	pressed(INPUT, "longPress")
	assert(presses[1] == "nav.back" and presses[2] == "you_bar_profile_button", "leaves the chat first")
	assert(#presses == 2, "waits until the profile button is there")
	missing = {}
	run_timers()
	assert(presses[3] == "you_bar_profile_button", "then opens the You screen")
	assert(presses[4] == "you.status_large_circle", "then the status picker, without a pause")
end

open_picker()
local count = #presses
pressed(INPUT, "longPress")
assert(#presses == count, "ignores another hold while the picker opens")
handlers["sheet.change"]({ state = "open", node = 7 })
run_timers()
assert(#opened == 1, "waits while the picker is open")
handlers["sheet.change"]({ state = "close", node = 6 })
assert(#timers == 0, "ignores other sheets that close")
handlers["sheet.change"]({ state = "close", node = 7 })
handlers["sheet.change"]({ state = "open", node = 8 })
run_timers()
assert(#opened == 1, "stays for the custom status sheet the picker opens")
handlers["sheet.change"]({ state = "close", node = 8 })
run_timers()
assert(opened[2] == "20", "goes back to the chat after the last sheet closes")

channel = "20"
open_picker()
run_timers()
assert(opened[3] == "20", "goes back to the chat when no picker opens")

handlers["sheet.change"]({ state = "open", node = 9 })
handlers["sheet.change"]({ state = "close", node = 9 })
assert(#timers == 0, "leaves sheets alone that you open yourself")

assert(listeners.status and listeners.collapse, "redraws when a switch changes")
user = nil
assert(build(INPUT) == nil, "draws nothing before Discord knows the account")
