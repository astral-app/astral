local intercept
local timers = {}
local toasts = {}
local released = {}
local responded = {}
local deleted = {}
local inserted = {}
astral = {
	i18n = { t = |key, values| -> values and $"{key}:{values.seconds}" or key },
	settings = { values = { seconds = 3 }, number = fn() end },
	time = {
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
		now_ms = || -> 0,
		iso = || -> "2026-12-06 12:00 UTC",
	},
	toasts = {
		show = fn(options)
			local toast = { options = options, content = options.content }
			toast.update = fn(self, changes)
				self.content = changes.content
			end
			toast.close = fn(self)
				self.closed = true
			end
			toasts[#toasts + 1] = toast
			return toast
		end,
	},
	net = {
		HOLD = "hold",
		intercept = fn(definition)
			intercept = definition
		end,
		release = fn(id)
			released[#released + 1] = id
		end,
		respond = fn(id, response)
			responded[#responded + 1] = { id = id, response = response }
		end,
	},
	discord = {
		me = || -> "1",
		user = |id| -> { id = id, username = "me" },
	},
	messages = {
		delete_local = fn(channel, id)
			deleted[#deleted + 1] = $"{channel}:{id}"
		end,
	},
	ui = {
		insert_text = fn(text, options)
			inserted[#inserted + 1] = { text = text, replace = options.replace }
		end,
	},
	json = {
		decode = |text| -> text == "BODY" and { content = "hello", nonce = "77" } or nil,
		encode = |value| -> value,
	},
}
dofile(arg[1])

local fn run_timers()
	local due = timers
	timers = {}
	for _, func in ipairs(due) do
		func()
	end
end

local fn send(id)
	return intercept.request({ id = id, method = "POST", path = "/api/v9/channels/5/messages", body = "BODY" })
end

assert(intercept.request({ id = "x", path = "/api/v9/channels/5/messages/9/ack" }) == nil, "ignores other paths")

assert(send("a") == "hold", "holds a send")
assert(toasts[1].content == "SENDING:3", "counts from the setting")
run_timers()
assert(toasts[1].content == "SENDING:2", "counts down each second")
run_timers()
assert(toasts[1].content == "SENDING:1" and #released == 0, "still held at the last second")
run_timers()
assert(released[1] == "a" and toasts[1].closed, "sends when the count ends")

assert(send("b") == "hold", "holds the next send")
toasts[2].options.buttons[1].on_press()
local answer = responded[1].response
assert(responded[1].id == "b" and answer.status == 200, "undo answers the request locally")
assert(answer.body.id == "77" and answer.body.author.id == "1" and answer.body.content == "hello", "the answer is the unsent message")
assert(deleted[1] == "5:77", "undo removes the pending message")
assert(inserted[1].text == "hello" and inserted[1].replace, "undo puts the text back")
run_timers()
assert(#released == 1, "an undone send never goes out")
print("undo-send ok")
