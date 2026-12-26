local subscription = astral.events.on(
	astral.Event.AppBackground,
		|| -> astral.log("Discord went away")
)
astral.events.off(subscription)

astral.settings.button("keyboard", "Watch the keyboard for ten seconds", fn()
	local tap = astral.events.tap(
		"@keyboardSettled",
			|| -> astral.log("the keyboard stopped moving")
	)
	astral.time.after(10_000, || -> astral.events.untap(tap))
end)
