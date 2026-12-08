export const examples: Record<string, string> = {
	"Greeting toast": `local general = astral.settings.section("General")
local enabled = general:switch("enabled", "Show greetings", true, { subtitle = "Greets you when Discord opens" })
general:choice("tone", "Tone", {
	astral.settings.option("warm", "Warm"),
	astral.settings.option("dry", "Dry"),
}, "warm")
local delay = astral.settings.number("delay", "Delay", { min = 0, max = 10, default = 2, subtitle = "Seconds" })

local fn greet()
	local me = astral.discord.user(astral.discord.me())
	local text = astral.settings.get("tone") == "warm" and $"Welcome back, {me.global_name}!" or "Hi."
	astral.toasts.success("Hello", { content = text })
end

if enabled then
	astral.time.after(delay * 1000, greet)
end

astral.settings.on_change("enabled", fn(on)
	if on then
		greet()
	end
end)
`,
	"Author pills": `astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	if node.author_id == astral.discord.me() then
		return astral.Pill("You"):color("#5865F2"):trailing()
	end
	if node:is_bot() then
		return astral.Pill("BOT"):shaped(astral.Shape.Op):color("#3BA55C")
	end
end)

astral.ui.decorate(astral.Target.ChannelName, fn(node)
	return astral.Pill("3 new"):color("#ED4245"):trailing()
end)

astral.ui.decorate(astral.Target.MemberName, fn(node)
	if node:is_bot() then
		return { text = "helper", color = "#F0B232", trailing = true }
	end
end)
`,
	"Message action and sheet": `astral.ui.message_action("Word count", fn(node)
	local message = node:message()
	local words = 0
	for _ in message.content:gmatch("%S+") do
		words += 1
	end
	local build = astral.ui.build
	astral.ui.sheet({
		title = "Word count",
		items = {
			build.heading($"{words} words"),
			build.text($"by {message.author.global_name}"),
			build.input("rename", { placeholder = "Type and press Enter" }),
			build.buttons({ { label = "Copy", action = "copy", style = "primary" }, { label = "Close", action = "close" } }),
		},
	}, fn(action, value)
		if action == "copy" then
			astral.ui.copy(tostring(words))
			astral.toasts.info("Copied", { content = $"{words}" })
		elseif action == "rename" then
			astral.toasts.show({ title = "You typed", content = value })
		end
	end)
end, { icon = "ic_text" })
`,
	"Composer button and dock": `astral.ui.composer_button("wave", { label = "Wave", icon = "ic_wave" }, fn()
	astral.ui.insert_text("👋 ")
end)

astral.ui.insert({ id = "chat-input-container" }, fn()
	return {
		row = true,
		background = "surface",
		radius = 12,
		padding = { 10, 4, 10, 4 },
		margin = { 16, 0, 16, 6 },
		children = {
			{ type = "text", text = "Drafting in #general", color = "text", size = 12 },
		},
	}
end)
`,
	"Events and timers": `local seen = 0
astral.events.on(astral.Event.MessageCreate, fn(payload)
	seen += 1
	print("message", payload.message.id, "seen", seen)
	if seen % 3 == 0 then
		astral.toasts.warning("Busy channel", { content = $"{seen} messages" })
	end
end)

local ticks = 0
local timer
timer = astral.time.every(1500, fn()
	ticks += 1
	print("tick", ticks)
	if ticks == 3 then
		astral.time.cancel(timer)
		astral.toasts.info("Timer done", { content = "Stopped after three ticks" })
	end
end)
`,
	"Pluto syntax": `local squares = {}
for i = 1, 5 do
	squares[#squares + 1] = (|x| -> x * x)(i)
end
print("squares", table.concat(squares, ", "))

class Counter
	fn __construct(start)
		self.value = start ?? 0
	end
	fn bump()
		self.value += 1
		return self
	end
end

print("counter", new Counter(41):bump().value)
print("json", astral.json.encode({ ok = true, list = { 1, 2, 3 } }))
`,
	"Shout command": `astral.commands.register({
	name = "shout",
	description = "Says it louder",
	options = {
		{ name = "text", description = "What to shout", type = astral.OptionType.String, required = true },
	},
	execute = fn(args)
		local text = args.text or ""
		return { send = { content = text:upper() .. "!!" } }
	end,
})
`,
	"Busy channel": `local seen = 0

astral.events.on(astral.Event.MessageCreate, fn(payload)
	seen += 1
	if seen > 2 then
		astral.toasts.warning("Busy channel", { content = $"{seen} messages since Discord opened. Send a few in the composer." })
	end
end)
`,
};

export const exampleDescriptions: Record<string, string> = {
	"Greeting toast": "Settings with a switch, a choice and a number, and a toast when Discord opens.",
	"Author pills": "Pills next to author names for you, bots and new members.",
	"Message action and sheet": "A message menu action that counts words and shows them in a sheet.",
	"Composer button and dock": "A button in the composer and a dock above it.",
	"Events and timers": "Reacts to gateway events and runs work on a timer.",
	"Pluto syntax": "A tour of Pluto's syntax on top of Lua.",
	"Shout command": "A command that sends your message in capitals.",
	"Busy channel": "Warns you when a channel gets busy.",
};
