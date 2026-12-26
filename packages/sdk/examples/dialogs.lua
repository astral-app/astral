local build = astral.ui.build

astral.ui.alert("Hello", "This is an alert.")
astral.ui.announce("Saved")
astral.settings.button("page", "Show a page", fn()
	astral.ui.sheet({
		title = "A page in a sheet",
		items = { build.spacer(12), build.web("<b>Hello</b>", { height = 120 }) },
	})
end)
astral.settings.button("calendar", "Add the movie night", fn()
	astral.ui.add_to_calendar({
		title = "Movie night",
		starts_at = astral.time.now_ms() + 3_600_000,
	})
end)
astral.settings.button(
	"notifications",
	"Open notification settings",
		|| -> astral.ui.open_settings("notifications")
)
astral.settings.button("share", "Share a link", || -> astral.ui.share("https://example.com"))
