local t = astral.i18n.t
local timestamps = require("lib.timestamps")

local ROW_BACKGROUND = 0x1FFFFFFF
local COPY_BUTTON_BACKGROUND = 0x26FFFFFF
local STYLE_NAMES = {
	R = "NAME_RELATIVE",
	t = "NAME_SHORT_TIME",
	T = "NAME_LONG_TIME",
	d = "NAME_SHORT_DATE",
	D = "NAME_LONG_DATE",
	f = "NAME_SHORT_FULL",
	F = "NAME_LONG_FULL",
	s = "NAME_SHORT_DATE_TIME",
	S = "NAME_LONG_DATE_TIME",
}

local settings = astral.settings

local styles_sheet
local open_picker

local fn style_row(moment, style, now)
	local markup = timestamps.markup(moment, style)
	local name = t(STYLE_NAMES[style])
	return {
		type = astral.SheetItemType.Row,
		background = ROW_BACKGROUND,
		radius = 12,
		padding = 14,
		spacing = 10,
		action = "insert:" .. style,
		items = {
			{
				type = astral.SheetItemType.Column,
				grow = true,
				spacing = 2,
				items = {
					{
						type = astral.SheetItemType.Text,
						text = timestamps.preview(moment, style, now, astral.i18n.locale),
						bold = true,
						lines = 1,
					},
					{
						type = astral.SheetItemType.Text,
						text = $"{name} · {markup}",
						color = astral.SheetColor.Muted,
						size = 13,
						lines = 1,
					},
				},
			},
			{
				type = astral.SheetItemType.Icon,
				name = "copy",
				size = 18,
				color = astral.SheetColor.Muted,
				background = COPY_BUTTON_BACKGROUND,
				radius = 16,
				padding = 7,
				action = "copy:" .. style,
				label = t("COPY_STYLE_LABEL", { style = name }),
			},
		},
	}
end

local fn styles_items(moment)
	local now = astral.time.now_ms()
	local items = {}
	for _, style in ipairs(timestamps.STYLES) do
		items[#items + 1] = style_row(moment, style, now)
	end
	items[#items + 1] = astral.ui.build.buttons({
		{ label = t("CHANGE_TIME"), action = "change", style = astral.ButtonStyle.Secondary },
	})
	return items
end

local fn close_styles()
	if styles_sheet then
		styles_sheet:close()
		styles_sheet = nil
	end
end

local fn on_style_action(moment, action)
	local kind, style = action:match("^(%a+):(%a)$")
	if action == "closed" then
		styles_sheet = nil
	elseif action == "change" then
		close_styles()
		open_picker(moment)
	elseif kind == "insert" then
		close_styles()
		astral.ui.insert_text(timestamps.markup(moment, style) .. " ")
	elseif kind == "copy" then
		astral.ui.copy(timestamps.markup(moment, style))
		astral.toasts.show({ title = t("PICKER_NAME"), content = t("COPIED") })
	end
end

local fn open_styles(moment)
	close_styles()
	styles_sheet = astral.ui.sheet(
		{ title = t("PICKER_BUTTON"), subtitle = t("STYLES_TITLE"), items = styles_items(moment), expanded = true },
		fn(action)
			on_style_action(moment, action)
		end
	)
end

local fn on_picked(picked)
	if picked then
		open_styles(picked - picked % 60000)
	end
end

open_picker = fn(start)
	$if ASTRAL_ANDROID then
		astral.ui.pick_date({ title = t("PICK_DATE"), mode = "date", initial = start }, fn(day)
			if day then
				astral.ui.pick_date({ title = t("PICK_TIME"), mode = "time", initial = day }, on_picked)
			end
		end)
	$else
		astral.ui.pick_date({ title = t("PICKER_TITLE"), mode = "datetime", initial = start }, on_picked)
	$end
end

astral.messages.transform(fn(content)
	if not settings.get("replace", true) or not content:find("`", 1, true) then
		return nil
	end
	local now = astral.time.now_ms()
	local replaced = timestamps.replace_times(content, now)
	return replaced != content and replaced or nil
end)

local fn style_choices()
	local choices = {}
	for index, style in ipairs(timestamps.STYLES) do
		choices[index] = { name = t(STYLE_NAMES[style]), value = style }
	end
	return choices
end

astral.commands.register({
	name = "timestamp",
	description = t("TIMESTAMP_DESC"),
	options = {
		{ name = "time", description = t("TIME_DESC"), type = astral.OptionType.String, required = true },
		{ name = "style", description = t("STYLE_DESC"), type = astral.OptionType.String, choices = style_choices() },
	},
	execute = fn(args)
		local now = astral.time.now_ms()
		local moment = timestamps.parse(tostring(args.time or ""), now)
		if not moment then
			return t("NOT_A_TIME", { time = tostring(args.time or "") })
		end
		return { send = { content = timestamps.markup(moment, args.style or "f") } }
	end,
})

settings.on_change("pickerButton", fn()
	astral.ui.refresh()
end)

astral.ui.composer_button("pick", {
	label = t("PICKER_BUTTON"),
	icon = "res://ic_mana_clock",
	visible = fn()
		return settings.get("pickerButton", true)
	end,
}, fn()
	open_picker(astral.time.now_ms())
end)
