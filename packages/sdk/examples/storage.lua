astral.storage.set("theme", "dark")
for _, key in ipairs(astral.storage.keys()) do
	astral.log($"{key} is stored")
end
astral.log($"{astral.storage.usage()} of {astral.storage.limit()} bytes used")

astral.events.on(astral.Event.Gateway, fn()
	astral.storage.account.set("draft", "hello")
	assert(astral.storage.account.get("draft", "") == "hello")
	assert(#astral.storage.account.keys() == 1)
	astral.storage.account.remove("draft")
	return nil
end, { astral.DispatchType.TypingStart })
