astral.events.on("gateway", fn(event)
	local drawn = event.type == "TYPING_START" and astral.crypto.random_bytes(1):byte()
	if drawn and drawn % 32 == 7 then
		error("unlucky")
	end
end)
