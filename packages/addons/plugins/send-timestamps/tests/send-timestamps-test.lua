package.path = arg[1]:gsub("main.lua$", "?.lua;") .. package.path

local HOUR = 3600 * 1000
local CHRISTMAS_EVE_18_UTC = 1798135200 * 1000
local NOW = CHRISTMAS_EVE_18_UTC - 2 * HOUR

local SUMMERS = {
	{ 1774746000, 1792890000 },
	{ 1806195600, 1824944400 },
}

local fn berlin_offset(moment)
	for _, summer in ipairs(SUMMERS) do
		if moment // 1000 >= summer[1] and moment // 1000 < summer[2] then
			return 2 * HOUR
		end
	end
	return HOUR
end

local transform, command, insert_build, insert_action, picker, sheet_handler
local inserted, copied, toasts, sheets, refreshed = {}, {}, {}, {}, 0
local values = {}

astral = {
	i18n = {
		locale = "en-GB",
		t = fn(key, args)
			if key == "WEEKDAY_AND_DATE" then
				return $"{args.weekday}, {args.date}"
			end
			return args and $"{key}:{args.time or args.style or args.count}" or key
		end,
		date = fn(_, options)
			local date = options.length == "long" and "24 December 2026" or "24/12/2026"
			return options.time and $"{date} 19:00" or date
		end,
	},
	settings = {
		get = fn(key, fallback)
			if values[key] == nil then
				return fallback
			end
			return values[key]
		end,
		on_change = fn() end,
	},
	time = {
		now_ms = || -> NOW,
		iso = fn(moment, options)
			local shown = options?.local_time and moment + berlin_offset(moment) or moment
			return os.date("!%Y-%m-%d %H:%M", shown // 1000)
		end,
	},
	messages = {
		transform = fn(func)
			transform = func
		end,
	},
	commands = {
		register = fn(spec)
			command = spec
		end,
	},
	OptionType = { String = "string" },
	SheetItemType = { Row = "row", Column = "column", Text = "text", Icon = "icon", Buttons = "buttons" },
	SheetColor = { Muted = "muted" },
	ButtonStyle = { Secondary = "secondary" },
	InsertNodeType = { View = "view", Image = "image" },
	Justify = { Center = "center" },
	Align = { Center = "center" },
	toasts = {
		show = fn(options)
			toasts[#toasts + 1] = options
		end,
	},
	ui = {
		build = { buttons = |entries| -> { type = astral.SheetItemType.Buttons, buttons = entries } },
		composer_button = fn(key, options, action)
			insert_build = || -> options.visible() and { action = key, icon = options.icon } or nil
			insert_action = action
		end,
		insert_text = fn(text)
			inserted[#inserted + 1] = text
		end,
		copy = fn(text)
			copied[#copied + 1] = text
		end,
		refresh = fn()
			refreshed += 1
		end,
		pick_date = fn(spec, callback)
			picker = { spec = spec, callback = callback }
		end,
		sheet = fn(spec, handler)
			local handle = { spec = spec }
			handle.close = fn(self)
				self.closed = true
			end
			sheets[#sheets + 1] = handle
			sheet_handler = handler
			return handle
		end,
	},
}

local timestamps = require("lib.timestamps")
local offset = timestamps.offset_ms(NOW)
assert(offset == HOUR, $"offset {offset}")

local tonight = timestamps.clock_time("19:00", NOW)
assert(tonight == CHRISTMAS_EVE_18_UTC, $"19:00 local is {tonight}")
assert(timestamps.clock_time("7:00 PM", NOW) == CHRISTMAS_EVE_18_UTC)
assert(timestamps.clock_time("16:00", NOW) == CHRISTMAS_EVE_18_UTC - 3 * HOUR + 24 * HOUR)
assert(timestamps.clock_time("12:00 AM", NOW) == CHRISTMAS_EVE_18_UTC + 5 * HOUR)
assert(timestamps.clock_time("13:00 PM", NOW) == nil)
assert(timestamps.clock_time("17:75", NOW) == nil)
assert(timestamps.clock_time("soon", NOW) == nil)

assert(timestamps.parse("2026-12-24 19:00", NOW) == CHRISTMAS_EVE_18_UTC)
assert(timestamps.parse("2026-12-24T19:00:30", NOW) == CHRISTMAS_EVE_18_UTC + 30000)
assert(timestamps.parse("2026-12-25", NOW) == CHRISTMAS_EVE_18_UTC + 5 * HOUR)
assert(timestamps.parse("2026-13-01", NOW) == nil)

assert(timestamps.markup(CHRISTMAS_EVE_18_UTC, "R") == "<t:1798135200:R>")
assert(
	timestamps.replace_times("meet at `19:00`, not `later` or 19:00", NOW)
		== "meet at <t:1798135200:t>, not `later` or 19:00"
)

local fn preview(style, locale)
	return timestamps.preview(CHRISTMAS_EVE_18_UTC, style, NOW, locale)
end
assert(preview("R") == "IN_HOURS:2", preview("R"))
assert(preview("t") == "19:00")
assert(preview("T") == "19:00:00")
assert(preview("t", "en-US") == "7:00 PM")
assert(preview("d") == "24/12/2026")
assert(preview("D") == "24 December 2026")
assert(preview("f") == "24 December 2026 19:00")
assert(preview("F") == "WEEKDAY_4, 24 December 2026 19:00", preview("F"))
assert(timestamps.relative(-3 * 24 * 3600) == "DAYS_AGO:3")
assert(timestamps.relative(60) == "IN_MINUTES:1")

assert(preview("s") == "24/12/2026, 19:00" and preview("S") == "24/12/2026, 19:00:00")
assert(preview("s", "en-US") == "24/12/2026, 7:00 PM")

local fn utc(text)
	local moment = timestamps.parse(text, NOW)
	return moment and os.date("!%Y-%m-%d %H:%M", moment // 1000)
end
assert(utc("2027-07-01 20:00") == "2027-07-01 18:00", "a summer date uses summer time")
assert(timestamps.preview(1814464800 * 1000, "t", NOW, "en-GB") == "20:00")
assert(utc("2026-10-24 12:00") == "2026-10-24 10:00" and utc("2026-10-26 12:00") == "2026-10-26 11:00")
assert(utc("2026-10-25 02:30") == "2026-10-25 00:30", "a time that comes twice means its first turn")
assert(utc("2027-03-28 02:30") == "2027-03-28 01:30", "a skipped time moves on by the skipped hour")
assert(utc("2027-03-28 01:30") == "2027-03-28 00:30" and utc("2027-03-28 03:30") == "2027-03-28 01:30")

local NIGHT_BEFORE_WINTER = 1792864800 * 1000
assert(timestamps.clock_time("19:00", NIGHT_BEFORE_WINTER) == NIGHT_BEFORE_WINTER + 24 * HOUR)

dofile(arg[1])

assert(transform("at `19:00`") == "at <t:1798135200:t>")
assert(transform("no times") == nil)
values.replace = false
assert(transform("at `19:00`") == nil)
values.replace = nil

local sent = command.execute({ time = "19:00", style = "R" })
assert(sent.send.content == "<t:1798135200:R>")
assert(command.execute({ time = "2026-12-24 19:00" }).send.content == "<t:1798135200:f>")
assert(command.execute({ time = "whenever" }) == "NOT_A_TIME:whenever")
local styles = command.options[2].choices
assert(#styles == 9 and styles[1].name == "NAME_RELATIVE" and styles[1].value == "R")

local button = insert_build()
assert(button.action == "pick" and button.icon == "res://ic_mana_clock")
values.pickerButton = false
assert(insert_build() == nil)
values.pickerButton = nil

local fn pick(moment)
	if ASTRAL_TEST_PLATFORM == "android" then
		picker.callback(moment)
		assert(picker.spec.mode == "time" and picker.spec.title == "PICK_TIME" and picker.spec.initial == moment)
	end
	picker.callback(moment)
end

insert_action({ channel_id = "5" })
if ASTRAL_TEST_PLATFORM == "android" then
	assert(picker.spec.mode == "date" and picker.spec.title == "PICK_DATE" and picker.spec.initial == NOW)
else
	assert(picker.spec.mode == "datetime" and picker.spec.initial == NOW)
end
picker.callback(nil)
assert(#sheets == 0)
pick(CHRISTMAS_EVE_18_UTC + 42000)
assert(#sheets == 1)
local rows = sheets[1].spec.items
snapshot("styles-sheet", "sheet", sheets[1].spec)
assert(sheets[1].spec.subtitle == "STYLES_TITLE")
assert(rows[1].action == "insert:R" and rows[1].items[1].items[2].text == "NAME_RELATIVE · <t:1798135200:R>")
assert(rows[7].items[1].items[1].text == "WEEKDAY_4, 24 December 2026 19:00")
assert(rows[1].items[2].action == "copy:R" and rows[1].items[2].background != nil)
assert(rows[1].items[2].label == "COPY_STYLE_LABEL:NAME_RELATIVE")

sheet_handler("copy:F")
assert(copied[1] == "<t:1798135200:F>" and toasts[1].content == "COPIED")
sheet_handler("insert:t")
assert(inserted[1] == "<t:1798135200:t> " and sheets[1].closed)

picker.callback(CHRISTMAS_EVE_18_UTC)
sheet_handler("change")
assert(sheets[2].closed and picker.spec.initial == CHRISTMAS_EVE_18_UTC)
