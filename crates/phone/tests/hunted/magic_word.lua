astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local content = event.data.content or ""
	if content == "!open sesame" then
		error("the door is stuck")
	end
end)
