astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local content = event.data.content or ""
	if #content > 2000 then
		local parts = nil
		astral.state.count = #parts
	end
end)
