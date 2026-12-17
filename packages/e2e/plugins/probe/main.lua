local general = astral.settings.section("General")
general:switch("loud", "Loud", false)
general:number("count", "Count", { min = 0, max = 10, default = 2 })

pressed = "nothing"

function insert(text)
	return astral.ui.insert_text(text, { replace = true })
end

function open_sheet()
	pressed = "nothing"

	astral.ui.sheet({
		title = "Probe sheet",
		items = {
			{ type = astral.SheetItemType.Text, text = "Drawn by the probe" },
			{
				type = astral.SheetItemType.Buttons,
				buttons = { { label = "Press the probe", action = "probe-button" } },
			},
		},
	}, fn(action)
		pressed = action
	end)
end

received = "nothing"

astral.events.on("gateway", fn(event)
	local content = event.data.content

	if type(content) == "string" and content:startswith("astral e2e:") then
		received = content
	end
end, { astral.DispatchType.MessageCreate })
