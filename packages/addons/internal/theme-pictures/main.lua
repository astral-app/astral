local t = astral.i18n.t

local PICTURE_NAME = "/astral-theme"

local fn theme_picture(menu)
	for menu.media ?? {} as address do
		if address:find(PICTURE_NAME, 1, true) then return address end
	end
	return nil
end

astral.ui.menu_action(t("ADD_THEME"), fn(menu)
	astral.client.add_theme_picture(theme_picture(menu))
end, {
	icon = "res://ic_mana_paint_palette",
	menus = { "media" },
	place = "top",
	when = |menu| -> theme_picture(menu) != nil,
})
