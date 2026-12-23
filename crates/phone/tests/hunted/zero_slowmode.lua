astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "CHANNEL_UPDATE" then
		astral.state.rate = 60 // math.tointeger(event.data.rate_limit_per_user or 0)
	end
end)
