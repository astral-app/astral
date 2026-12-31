astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local content = event.data.content or ""
	if content:match("^[A-Z][a-z]+:%d%d$") then
		error("a shaped text")
	end
end)
