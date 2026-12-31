astral.events.on("gateway", fn(event)
	if event.type != "TYPING_START" then return end
	astral.net.request({ url = "https://api.example.com/items" }, fn(response)
		if response.status != 200 then return end
		local data = response.json
		if response.body:startswith("<!DOCTYPE") then
			astral.log(data.title)
		end
	end)
end)
