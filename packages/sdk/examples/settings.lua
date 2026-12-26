local Size = astral.enum("Size", { Small = "small", Large = "large" })

astral.settings.color("accent", "Accent colour", "#5865F2")
astral.settings.entities("people", "People to watch", "users")
astral.settings.apply_schema({
	{ key = "size", type = "text", title = "Size", default = Size.Small, max_length = 10 },
})

fn astral.on_setting(key, value)
	astral.log($"{key} is now {value}")
end
