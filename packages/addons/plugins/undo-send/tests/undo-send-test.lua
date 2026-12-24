local hold
local timers = {}
local toasts = {}
local released = {}
local cancelled = {}
local inserted = {}
astral = {
	i18n = { t = |key, values| -> values and $"{key}:{values.seconds}" or key },
	settings = { values = { seconds = 3 }, number = fn() end },
	time = {
		after = fn(_, func)
			timers[#timers + 1] = func
		end,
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
	net = { HOLD = "hold" },
	messages = {
		hook = fn(hooks)
			hold = hooks.send
		end,
	},
	ui = {
		insert_text = fn(text, options)
			inserted[#inserted + 1] = { text = text, replace = options.replace }
		end,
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
	local message = { content = "hello" }
	message.release = fn()
		released[#released + 1] = id
	end
	message.cancel = fn()
		cancelled[#cancelled + 1] = id
	end
	return hold({ content = "hello" }, message)
end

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
assert(#cancelled == 1 and cancelled[1] == "b", "undo keeps the message unsent")
assert(inserted[1].text == "hello" and inserted[1].replace, "undo puts the text back")
run_timers()
assert(#released == 1, "an undone send never goes out")
print("undo-send ok")
