local t = astral.i18n.t
local settings = astral.settings.section(t("TEXT"))
settings:number("scale", t("SCALE"), {
	min = 50,
	max = 200,
	step = 5,
	default = 115,
	subtitle = t("SCALE_SUBTITLE"),
})

astral.ui.patch({ id = "message.content:" }, {
	text_scale = { setting = "scale", default = 115, times = 0.01 },
})
