astral.events.on("gateway", fn(event)
	if event.type == "TYPING_START" then
		math.randomseed()
		if math.random(1, 50) == 7 then
			error("unlucky")
		end
	end
end)
