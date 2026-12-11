local t = astral.i18n.t

local shown = astral.settings.switch("show", t("SHOW"), true, { subtitle = t("SHOW_SUBTITLE"), icon = "res://astral_logo-simple" })
astral.client.set_cutout(shown)
astral.settings.on_change("show", fn(value)
	astral.client.set_cutout(value == true)
end)
