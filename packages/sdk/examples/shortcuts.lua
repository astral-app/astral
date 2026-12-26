local shortcut

astral.settings.switch("keyboard", "Command K says hello", false)
astral.settings.on_change("keyboard", fn(on)
	if on then
		shortcut = astral.keys.register(
			{ input = "k", modifiers = { "command" }, title = "Say hello" },
				|| -> astral.log("hello")
		)
	elseif shortcut then
		astral.keys.unregister(shortcut)
	end
end)

astral.intents.register({ id = "hello", title = "Say hello", run = || -> astral.log("hello") })
astral.intents.unregister("hello")
