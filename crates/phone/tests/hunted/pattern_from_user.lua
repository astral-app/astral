astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local content = event.data.content or ""
	astral.state.found = ("some words"):find(content)
end)
