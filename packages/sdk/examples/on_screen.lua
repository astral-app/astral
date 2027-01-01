astral.ui.hide("Send a gift")
astral.time.after(100, || -> astral.ui.show("Send a gift"))

astral.ui.entrance({ id = "message-row" }, { from = { opacity = 0 } })
astral.ui.motion("fade", false)
astral.ui.region("composer-floating", { type = astral.InsertNodeType.Text, text = "Hello" })

local size = astral.ui.measure({ type = astral.InsertNodeType.Text, text = "Hello", size = 14 })
astral.log($"{size.width} points wide")

local listener = astral.ui.on({ id = "send" }, "press", fn(node)
	astral.ui.animate(node, { scale = 1.2 }, { stiffness = 200 })
	astral.ui.drag(node, { points = { { x = 0, y = 0 }, { x = 0, y = -80 } } })
	astral.score.play({
		{ notes = { { pitch = 36 } }, voice = astral.NoteVoice.Wood, haptics = { { sharpness = 0.2 } }, node = node, to = { translate_x = 12 } },
		{ time = 90, node = node, to = { translate_x = 0 } },
	})
	return nil
end)
astral.time.after(200, || -> astral.ui.off(listener))
astral.ui.keep_awake(false)

astral.settings.button("hold", "Hold the send button", fn()
	local sent, problem = astral.ui.send_event("send", "longPress")
	astral.log(sent and "held it" or problem)
end)

astral.settings.button("last_first", "Put the last direct message first", fn()
	local rows = astral.ui.row_keys("dm.row:")
	astral.ui.order_rows("dm.row:", { rows[#rows] })
end)
