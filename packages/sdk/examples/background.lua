astral.events.on(astral.Event.BackgroundRefresh, fn()
	local slot = astral.background.hold()
	if slot then
		astral.time.after(500, || -> astral.background.release(slot))
	end
end)

astral.settings.button("export", "Export everything", fn()
	astral.background.continue("Exporting", fn(_, job)
		astral.background.progress(job, 0.5, "Half done")
		astral.background.release(job)
	end)
end)
