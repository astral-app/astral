local t = astral.i18n.t
local build = astral.ui.build
local Pill, Shape = astral.Pill, astral.Shape

local MINUTE_MS = 60000
local DAY_MS = 86400000
local NOON, HALF_DAY = 12, 12
local HTTP_UNAUTHORIZED = 401

local BANNER = "profile-banner-color"
local CHIP_BACKGROUND = 0xB3000000
local CHIP_TEXT = 0xFFFFFFFF
local CHIP_TEXT_SIZE = 12
local CHIP_RADIUS = 4
local CHIP_PADDING = { 8, 4, 8, 4 }
local CHIP_MARGIN = { 0, 0, 16, 16 }

local DIRECT_MESSAGE = 1
local NO_GUILD = "00000000000000000000"

local DATABASE = "https://timezone.creations.works"
local DATABASE_FILE = "database"
local CALLBACK = $"{DATABASE}/auth/discord/callback"
local CLIENT_ID = "1377021506810417173"
local JSON_HEADERS = { Accept = "application/json" }

local settings = astral.settings.section(t("SETTINGS"))
settings:switch("showOwnTimezone", t("SHOW_OWN"), true)
settings:switch("twentyFourHourFormat", t("CLOCK_24H"), false)
settings:switch("showDayOfWeek", t("SHOW_WEEKDAY"), false)
settings:switch("showTimezoneInfo", t("SHOW_ZONE"), true)
settings:switch("showMessageHeaderTime", t("IN_MESSAGES"), true)
settings:switch("recipientTimezoneInDms", t("DM_RECIPIENT"), false, t("DM_RECIPIENT_SUBTITLE"))
settings:switch("showProfileTime", t("IN_PROFILES"), true)
settings:switch("showLocalTimezone", t("SHOW_LOCAL"), false, t("SHOW_LOCAL_SUBTITLE"))

local database_settings = astral.settings.section(t("DATABASE"))
database_settings:switch("useDatabase", t("USE_DATABASE"), true, t("USE_DATABASE_SUBTITLE"))
database_settings:switch(
	"preferDatabaseOverLocal",
	t("PREFER_DATABASE"),
	true,
	t("PREFER_DATABASE_SUBTITLE")
)

local values = astral.settings.values

local fn toast(key)
	astral.ui.toast(t("TIMEZONES"), t(key))
end

-- The database as lines of `<user id>=<time zone>`. A table of its thousands of people would fill most of the plugin's memory.
local database = ""
local found = {}
local chosen = astral.storage.get("timezones") or {}

local fn use_database(lines)
	database = lines
	found = {}
	astral.ui.refresh()
end

local fn in_database(user_id)
	if found[user_id] == nil then
		local _, last = database:find($"\n{user_id}=", 1, true)
		found[user_id] = last and database:match("^[^\n]+", last + 1) or false
	end
	return found[user_id] or nil
end

local fn zone_of(user_id)
	local own = chosen[user_id]
	if values.useDatabase != false and (values.preferDatabaseOverLocal != false or not own) then
		return in_database(user_id) or own
	end
	return own
end

local fn lines_of(body)
	return (body:gsub('"(%d+)":{[^{}]*"timezone":"([^"]*)"[^{}]*},?', "\n%1=%2\n"))
end

local fn load_database(done)
	astral.net.request({ url = $"{DATABASE}/list", headers = JSON_HEADERS }, fn(response)
		if not response?.ok then
			if done then
				done(false)
			end
			return
		end
		astral.worker.run(lines_of, response.body, fn(lines)
			local is_read = type(lines) == "string" and lines:find("%d=%a") != nil
			if is_read then
				astral.files.write(DATABASE_FILE, lines)
				use_database(lines)
			end
			if done then
				done(is_read)
			end
		end)
	end)
end

local fn start_database()
	if values.useDatabase == false then
		return
	end
	local info = astral.files.info(DATABASE_FILE)
	if info and database == "" then
		use_database(astral.files.read(DATABASE_FILE) or "")
	end
	if not info or astral.time.now_ms() - info.modified > DAY_MS then
		load_database()
	end
end

local fn short_time(zone, milliseconds)
	local at = astral.time.parts(milliseconds, { zone = zone.name })
	local time
	if values.twentyFourHourFormat == true then
		time = string.format("%02d:%02d", at.hour, at.minute)
	else
		local hour = at.hour % HALF_DAY
		time = string.format(
			"%d:%02d %s",
			hour == 0 and HALF_DAY or hour,
			at.minute,
			at.hour < NOON and "AM" or "PM"
		)
	end
	return values.showDayOfWeek == true and $"{t($"DAY_{at.weekday}")} {time}" or time
end

local fn is_local(zone, milliseconds)
	return zone.offset_minutes == astral.time.parts(milliseconds).offset_minutes
end

local fn shown_time(user_id, milliseconds)
	local name = zone_of(user_id)
	local zone = name and astral.time.zone(name, milliseconds)
	if not zone then
		return nil
	end
	local time = short_time(zone, milliseconds)
	if values.showTimezoneInfo == false then
		return time, zone
	end
	if values.showLocalTimezone != true and is_local(zone, milliseconds) then
		return t("LOCAL"), zone
	end
	return $"{time} {zone.abbreviation}", zone
end

-- Dates are written for the phone's own time zone, so the time moves by as much as the clocks differ.
local fn long_time(zone, milliseconds)
	local ahead = zone.offset_minutes - astral.time.parts(milliseconds).offset_minutes
	local date = astral.i18n.date(milliseconds + ahead * MINUTE_MS, {
		length = "long",
		time = true,
	})
	return $"{date} ({(zone.name:gsub("_", " "))})"
end

local fn explain(user_id, milliseconds)
	local _, zone = shown_time(user_id, milliseconds)
	if zone then
		astral.ui.tooltip(long_time(zone, milliseconds))
	end
end

local fn recipient(channel_id)
	local channel = channel_id and astral.discord.stored("channels", $"{NO_GUILD}:{channel_id}")
	return channel?.type == DIRECT_MESSAGE
		and (channel.recipient_ids?[1] or channel.recipients?[1]?.id)
		or nil
end

local fn message_user(node)
	local user_id = node.user_id
	if user_id != astral.discord.me() then
		return user_id
	end
	local other = values.recipientTimezoneInDms == true and recipient(node.channel_id)
	return other or (values.showOwnTimezone != false and user_id) or nil
end

astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	if values.showMessageHeaderTime == false or not node.message_id or not node.user_id then
		return nil
	end
	local user_id = message_user(node)
	local time = user_id and shown_time(user_id, astral.snowflake.timestamp(node.message_id))
	return time and Pill($"({time})"):shaped(Shape.Text):on_press("time") or nil
end, fn(node)
	local user_id = message_user(node)
	if user_id then
		explain(user_id, astral.snowflake.timestamp(node.message_id))
	end
end)

local profile_user
local is_ticking = false

local fn redraw_profile()
	astral.ui.refresh({ element = BANNER })
end

astral.ui.relabel(astral.Target.ProfileName, fn(node)
	if node.user_id and node.user_id != profile_user then
		profile_user = node.user_id
		astral.time.after(0, redraw_profile)
	end
	return nil
end)

local fn redraw_at_next_minute()
	if is_ticking then
		return
	end
	is_ticking = true
	astral.time.after(MINUTE_MS - astral.time.now_ms() % MINUTE_MS, fn()
		is_ticking = false
		redraw_profile()
	end)
end

astral.ui.insert(BANNER, fn()
	if values.showProfileTime == false or not profile_user then
		return nil
	end
	if profile_user == astral.discord.me() and values.showOwnTimezone == false then
		return nil
	end
	local time = shown_time(profile_user, astral.time.now_ms())
	if not time then
		return nil
	end
	redraw_at_next_minute()
	return {
		type = astral.InsertNodeType.View,
		absolute = true,
		fill = true,
		fill_height = true,
		justify = astral.Justify.End,
		align = astral.Align.End,
		children = {
			{
				type = astral.InsertNodeType.View,
				background = CHIP_BACKGROUND,
				radius = CHIP_RADIUS,
				padding = CHIP_PADDING,
				margin = CHIP_MARGIN,
				action = "time",
				label = time,
				children = {
					{
						type = astral.InsertNodeType.Text,
						text = time,
						size = CHIP_TEXT_SIZE,
						color = CHIP_TEXT,
					},
				},
			},
		},
	}
end, || -> profile_user and explain(profile_user, astral.time.now_ms()))

local known_zones

local fn zones()
	known_zones ??= astral.time.zones()
	return known_zones
end

local fn readable(name)
	return (name:gsub("_", " "))
end

local fn regions()
	local names, seen = {}, {}
	for zones() as name do
		local region = name:match("^[^/]+")
		if not seen[region] then
			seen[region] = true
			names[#names + 1] = region
		end
	end
	return names
end

local fn zones_matching(query)
	local wanted = astral.i18n.fold(query)
	local names = {}
	for zones() as name do
		if astral.i18n.fold(readable(name)):find(wanted, 1, true) then
			names[#names + 1] = name
		end
	end
	return names
end

local fn zone_row(name)
	local zone = astral.time.zone(name)
	return build.row(
		{ action = $"pick:{name}" },
		{ build.text($"{readable(name)} ({zone.abbreviation})") }
	)
end

-- Lists the regions first, because a phone knows hundreds of time zones.
local fn zone_items(state)
	local items = {
		build.input("search", {
			value = state.query,
			placeholder = t("SEARCH"),
			send_label = t("SEARCH"),
		}),
	}
	if state.current then
		items[#items + 1] = build.heading(readable(state.current))
	end
	if state.region then
		items[#items + 1] = build.button(t("BACK"), "back")
	end
	if state.query == "" and not state.region then
		for regions() as region do
			items[#items + 1] = build.row({ action = $"region:{region}" }, { build.text(region) })
		end
		return items
	end
	local names = zones_matching(state.region and $"{state.region}/" or state.query)
	if #names == 0 then
		items[#items + 1] = build.text(t("NO_MATCH"))
	end
	for names as name do
		items[#items + 1] = zone_row(name)
	end
	return items
end

local fn pick_zone(current, can_delete, done)
	local view
	local fn finish(name)
		view:close()
		done(name)
	end
	view = astral.ui.mount(
			|state| -> {
				title = t("SELECT"),
				expanded = true,
				items = zone_items(state),
				footer = can_delete and {
					build.button(t("DELETE"), "delete", { style = astral.ButtonStyle.Danger }),
				} or nil,
			},
		{ query = "", current = current },
		{
			search = |_state, text| -> { query = text or "", region = false },
			region = |_state, _text, region| -> {
				region = region != "UTC" and region,
				query = region == "UTC" and region or "",
			},
			back = || -> { region = false },
			pick = |_state, _text, name| -> finish(name),
			delete = || -> finish(nil),
		}
	)
end

astral.ui.menu_action(t("SET_TIMEZONE"), fn(menu)
	local user_id = menu.user_id
	pick_zone(chosen[user_id], chosen[user_id] != nil, fn(name)
		chosen[user_id] = name
		astral.storage.set("timezones", chosen)
		astral.ui.refresh()
	end)
end, {
	icon = "res://ic_mana_clock",
	when = |menu| -> menu.user_id != nil,
	menus = { "user" },
})

local fn request_database(method, path, body, done)
	local headers = { Accept = "application/json", Cookie = astral.secrets.get("session") }
	if body then
		headers["Content-Type"] = "application/x-www-form-urlencoded"
	end
	astral.net.request(
		{ url = $"{DATABASE}{path}", method = method, headers = headers, body = body },
		done
	)
end

local fn finish_sign_in(location, done)
	astral.net.request({ url = location, headers = JSON_HEADERS }, fn(response)
		local session = response?.headers?["set-cookie"]?:match("^[^;]+")
		if not response?.ok or not session then
			toast("SIGN_IN_FAILED")
			return
		end
		astral.secrets.set("session", session)
		done()
	end)
end

local fn sign_in(done)
	local query = $"client_id={CLIENT_ID}&response_type=code&scope=identify&redirect_uri={url.encode(CALLBACK)}"
	astral.discord.request({
		method = "POST",
		path = $"/oauth2/authorize?{query}",
		body = { permissions = "0", authorize = true, integration_type = 0 },
	}, fn(response)
		if response?.error == "declined" then
			return
		end
		local location = response?.ok and response.json?.location
		if type(location) == "string" and location:sub(1, #CALLBACK) == CALLBACK then
			finish_sign_in(location, done)
			return
		end
		astral.ui.web_auth($"https://discord.com/oauth2/authorize?{query}", CALLBACK, fn(address)
			if type(address) == "string" and address:find("[?&]code=") then
				finish_sign_in(address, done)
			end
		end)
	end)
end

local fn change_database(method, path, body, done)
	local fn attempt(is_last)
		request_database(method, path, body, fn(response)
			if response?.status == HTTP_UNAUTHORIZED and not is_last then
				sign_in(|| -> attempt(true))
			elseif response?.ok then
				done()
			else
				toast("FAILED")
			end
		end)
	end
	if astral.secrets.get("session") then
		attempt(false)
	else
		sign_in(|| -> attempt(true))
	end
end

-- What the database says about yourself until it is downloaded again.
local fn remember_own(name)
	found[astral.discord.me()] = name or false
	astral.ui.refresh()
end

database_settings:button("setDatabaseTimezone", t("SET_DATABASE"), fn()
	pick_zone(in_database(astral.discord.me()), false, fn(name)
		change_database("POST", "/set", $"timezone={url.encode(name)}", fn()
			remember_own(name)
			toast("SAVED")
		end)
	end)
end)
database_settings:button("resetDatabaseTimezone", t("RESET_DATABASE"), fn()
	change_database("DELETE", "/delete", nil, fn()
		remember_own(nil)
		toast("DELETED")
	end)
end)
database_settings:button("refreshDatabase", t("REFRESH_DATABASE"), fn()
	load_database(|is_read| -> toast(is_read and "REFRESHED" or "FAILED"))
end)

astral.settings.on_change("useDatabase", start_database)
start_database()
