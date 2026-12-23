astral.events.on(astral.Event.GatewaySend, fn(frame)
	local data = frame.data
	if data.guild_id == nil and data.self_video then
		error("no title for " .. data.missing.name)
	end
end, { "4" })
