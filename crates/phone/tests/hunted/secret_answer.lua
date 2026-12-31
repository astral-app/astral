astral.events.on("gateway", fn(event)
	if event.type != "TYPING_START" then return end
	astral.net.request({ url = "https://api.example.com/items" }, fn(response)
		local data = response.json
		if type(data) == "table" and type(data.account) == "table" and data.account.plan == "gold" and data.account.years == 12 then
			error("golden")
		end
	end)
end)
