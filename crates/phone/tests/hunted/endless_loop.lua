astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local rest = event.data.content or ""
	while rest:contains("  ") do
		rest = rest .. ""
	end
end)
