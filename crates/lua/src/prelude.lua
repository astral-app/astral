local astral = astral
local native = {
	switch = astral.settings.switch,
	button = astral.settings.button,
	get = astral.settings.get,
	set = astral.settings.set,
	choice = astral.settings.choice,
	number = astral.settings.number,
	text = astral.settings.text,
	decorate = astral.ui.decorate,
	relabel = astral.ui.relabel,
	composer = astral.ui.composer,
	message_background = astral.ui.message_background,
	patch = astral.ui.patch,
	hide = astral.ui.hide,
	on = astral.ui.on,
	show = astral.ui.show,
	insert = astral.ui.insert,
	region_mount = astral.ui.region_mount,
	region_node = astral.ui.region_node,
	region_update = astral.ui.region_update,
	region_remove = astral.ui.region_remove,
	keep_origin = astral.ui.keep_origin,
	register_composer_button = astral.ui.register_composer_button,
	composer_in_pill = astral.ui.composer_in_pill,
	toast = astral.ui.toast,
	web_auth = astral.ui.web_auth,
	sheet = astral.ui.sheet,
	sheet_update = astral.ui.sheet_update,
	sheet_close = astral.ui.sheet_close,
	cancel_web_auth = astral.ui.cancel_web_auth,
	style_text = astral.ui.style_text,
	message_action = astral.ui.message_action,
	menu_action = astral.ui.menu_action,
	permission = astral.discord.permission,
	enums = astral.enums,
	picked = astral.media?.picked,
	picked_url = astral.media?.picked_url,
	platform_supports = astral.platform_supports,
	mark_task = astral.mark_task,
	enter_task = astral.enter_task or fn() end,
	leave_task = astral.leave_task or fn() end,
	lazy_field = astral.lazy_field,
	lazy_all = astral.lazy_all,
	register_lazy = astral.register_lazy,
	answer_json = astral.answer_json,
	answer_body = astral.answer_body,
	register_answer = astral.register_answer,
	closest = astral.closest,
	shown_string = astral.shown_string,
	shown_ending = astral.shown_ending,
	encode_like = astral.encode_like,
	add_layer = astral.add_layer,
	redraw_layers = astral.redraw_layers,
	remove_layer = astral.remove_layer,
	live_follow = astral.live_follow,
	live_count = astral.live_count,
	live_rows = astral.live_rows,
	live_remove = astral.live_remove,
	remove_registration = astral.remove_registration,
	needs_discord_api = astral.needs_discord_api,
	preview_send = astral.preview_send,
	hooks_every_send = astral.hooks_every_send,
	fail_held = astral.fail_held,
	drawn_node = astral.drawn_node,
	refusal_text = astral.refusal_text,
	read_synced_settings = astral.read_synced_settings,
	change_synced_settings = astral.change_synced_settings,
}
astral.read_synced_settings = nil
astral.change_synced_settings = nil
astral.needs_discord_api = nil
astral.platform_supports = nil
astral.mark_task = nil
astral.enter_task = nil
astral.leave_task = nil
astral.lazy_field = nil
astral.lazy_all = nil
astral.register_lazy = nil
astral.answer_json = nil
astral.answer_body = nil
astral.register_answer = nil
astral.closest = nil
astral.encode_like = nil
astral.add_layer = nil
astral.redraw_layers = nil
astral.remove_layer = nil
astral.remove_registration = nil
astral.live_follow = nil
astral.live_count = nil
astral.live_rows = nil
astral.live_remove = nil
astral.preview_send = nil
astral.hooks_every_send = nil
astral.fail_held = nil
astral.drawn_node = nil
astral.refusal_text = nil
astral.shown_string = nil
astral.shown_ending = nil
astral.ui.keep_origin = nil

local lazy_states = setmetatable({}, { __mode = "k" })
local lazy_meta = {}

local decode_json = astral.json?.decode
local response_meta = {}

local fn with_json(response)
	setmetatable(response, nil)
	if response.json == nil and type(response.body) == "string" then
		response.json = decode_json(response.body)
	end
	return response
end

response_meta.__index = fn(response, key)
	if key == "json" then
		return with_json(response).json
	end
end
response_meta.__pairs = fn(response)
	return next, with_json(response), nil
end

local fn lazy_materialize(proxy)
	if getmetatable(proxy) == response_meta then
		return with_json(proxy)
	end
	local state = lazy_states[proxy]
	if not state.full then
		for key, value in pairs(native.lazy_all(state.raw) or {}) do
			if state.shadow[key] == nil and not state.gone[key] then
				state.shadow[key] = value
			end
		end
		state.full = true
		state.raw = nil
	end
	return state.shadow
end

lazy_meta.__index = fn(proxy, key)
	local state = lazy_states[proxy]
	local value = state.shadow[key]
	if value != nil or state.full or state.gone[key] or type(key) != "string" then
		return value
	end
	value = native.lazy_field(state.raw, key)
	state.shadow[key] = value
	return value
end

lazy_meta.__newindex = fn(proxy, key, value)
	local state = lazy_states[proxy]
	state.shadow[key] = value
	state.gone[key] = value == nil or nil
end

lazy_meta.__pairs = fn(proxy)
	return next, lazy_materialize(proxy), nil
end
lazy_meta.__len = |proxy| -> #lazy_materialize(proxy)

if native.register_lazy then
	native.register_lazy(fn(raw)
		local proxy = setmetatable({}, lazy_meta)
		lazy_states[proxy] = { raw = raw, shadow = {}, gone = {}, full = false }
		return proxy
	end, lazy_materialize, lazy_meta, response_meta)
end
if native.register_answer then
	local answer_meta = {}
	local fn read_part(response, key)
		local value
		if key == "json" then
			value = native.answer_json()
		elseif key == "body" then
			value = native.answer_body()
		end
		rawset(response, key, value)
		return value
	end
	answer_meta.__index = fn(response, key)
		if key == "json" or key == "body" then
			return read_part(response, key)
		end
	end
	answer_meta.__pairs = fn(response)
		if rawget(response, "body") == nil then
			read_part(response, "body")
		end
		return next, response, nil
	end
	native.register_answer(answer_meta)
end
astral.enums = nil
astral.ui.register_composer_button = nil
astral.ui.region_mount, astral.ui.region_node, astral.ui.region_update, astral.ui.region_remove = nil, nil, nil, nil
astral.ui.composer_in_pill = nil

if astral.media then
	astral.media.picked_url = nil
	fn astral.media.picked(uri)
		local media = native.picked(uri)
		if not media or media.type != astral.PickedMediaType.Video then
			return media
		end
		return setmetatable(media, {
			__index = fn(_, key)
				return key == "url" and native.picked_url(uri) or nil
			end,
		})
	end
end

fn astral.enum(name, members)
	local frozen = {}
	for key, value in members do
		frozen[key] = value
	end
	return setmetatable({}, {
		__name = name,
		__index = fn(_, key)
			local value = frozen[key]
			if value == nil then
				local names = {}
				for member in frozen do
					names[#names + 1] = tostring(member)
				end
				local meant = native.closest(tostring(key), table.concat(names, "\n"))
				error($"{name} has no member '{tostring(key)}'{meant}", 2)
			end
			return value
		end,
		__newindex = fn()
			error($"{name} is read-only", 2)
		end,
		__pairs = fn()
			return next, frozen, nil
		end,
		__tostring = || -> $"enum {name}",
	})
end

fn astral.class(name, parent)
	local class = {}
	class.__index = class
	class.__name = name
	class.super = parent
	class.__tostring = fn(instance)
		if instance.describe then
			return $"{name}({instance:describe()})"
		end
		return name
	end

	fn class.new(...)
		local instance = setmetatable({}, class)
		if instance.init then
			instance:init(...)
		end
		return instance
	end

	fn class.is(value)
		local meta = getmetatable(value)
		while meta do
			if meta == class then
				return true
			end
			meta = meta.super
		end
		return false
	end

	return setmetatable(class, {
		__index = parent,
		__call = fn(_, ...)
			return class.new(...)
		end,
	})
end

local Registration = astral.class("Registration")

fn Registration:init(handles)
	self.handles = handles
end

fn Registration:remove()
	local removed = false
	for _, handle in ipairs(self.handles) do
		removed = native.remove_registration(handle) or removed
	end
	return removed
end

local fn returns_registration(owner, names)
	for _, name in ipairs(names) do
		local register = owner[name]
		if register then
			owner[name] = |...| -> Registration({ register(...) })
		end
	end
end

returns_registration(astral.ui, { "image_rewrite", "profile_tab", "style_sheets", "text_transform" })
returns_registration(astral.messages or {}, { "on_control", "transform" })
returns_registration(astral.media or {}, { "on_save" })

local enum_members = native.enums

local lazy_namespaces

setmetatable(astral, {
	__index = fn(namespace, name)
		local build = lazy_namespaces and lazy_namespaces[name]
		if build then
			local built = build()
			rawset(namespace, name, built)
			return built
		end
		local members = enum_members[name]
		if members == nil then
			return nil
		end
		local enum = astral.enum(name, members)
		rawset(namespace, name, enum)
		return enum
	end,
})

local fn known_dispatch(name)
	for _, value in enum_members.DispatchType do
		if value == name then
			return true
		end
	end
	return false
end

local fn closest_dispatch(name)
	local names = {}
	for _, value in enum_members.DispatchType do
		names[#names + 1] = value
	end
	return native.closest(tostring(name), table.concat(names, "\n"))
end

local fn nothing() end

fn astral.each(list)
	if type(list) != "table" then
		return nothing
	end
	local index = 0
	return fn()
		index += 1
		return list[index], index
	end
end

if astral.events then
	fn astral.events.gateway(handlers, options)
		local types = {}
		for name, handler in type(handlers) == "table" and handlers or {} do
			if not known_dispatch(name) then
				error($"astral.events.gateway: no event is called '{tostring(name)}'{closest_dispatch(name)}; astral.events.on takes any name", 2)
			elseif type(handler) != "function" then
				error($"astral.events.gateway: {name} needs a function", 2)
			end
			types[#types + 1] = name
		end
		if #types == 0 then
			error("astral.events.gateway: give a table with a function for each event", 2)
		end
		table.sort(types)
		types.checked = options?.checked == true
		return astral.events.on(astral.Event.Gateway, |event| -> handlers[event.type](event.data, event), types)
	end
end

local API_PATH = "^/api/v%d+"

local fn read_route(route)
	local method, template = tostring(route):match("^(%u+) (/%S*)$")
	if not method then
		error("astral.net.intercept: '" .. tostring(route) .. "' is not a route like 'GET /channels/{channel_id}/messages'", 3)
	end
	local names = {}
	local pattern = template:gsub("[%-%.%+%*%?%[%]%(%)%^%$%%]", "%%%0"):gsub("{([%w_]+)}", fn(name)
		names[#names + 1] = name
		return name:find("_id$") and "(%d+)" or "([^/]+)"
	end)
	return method, $"{API_PATH}{pattern}$", names
end

local may_wait

if astral.net?.intercept then
	local native_intercept = astral.net.intercept

	local fn intercept(options)
		local waiting = {}
		for key, value in options do
			waiting[key] = value
		end
		waiting.request = may_wait(options.request)
		waiting.expired = may_wait(options.expired, true)
		return native_intercept(waiting)
	end

	fn astral.net.intercept(options)
		if type(options) != "table" then
			return Registration({ native_intercept(options) })
		elseif options.route == nil then
			return Registration({ intercept(options) })
		elseif options.path != nil or options.method != nil then
			error("astral.net.intercept: give a route, or a path and method, not both", 2)
		end
		local method, pattern, names = read_route(options.route)
		local fn with_names(callback)
			return callback and fn(request, ...)
				local found = { request.path:match(pattern) }
				for index, name in ipairs(names) do
					request[name] = found[index]
				end
				return callback(request, ...)
			end
		end
		local handle = intercept({
			method = method,
			path = pattern,
			required = options.required,
			request = with_names(options.request),
			response = with_names(options.response),
			failed = with_names(options.failed),
			expired = with_names(options.expired),
		})
		return Registration({ handle })
	end
end

local permission_members = native.permission
astral.discord.permission = nil

local fn combine(...)
	local bits = 0
	for index = 1, select("#", ...) do
		bits = bits | (select(index, ...) or 0)
	end
	return bits
end

local fn has_any(granted, ...)
	return granted != nil and granted & combine(...) != 0
end

local fn has_all(granted, ...)
	local wanted = combine(...)
	return granted != nil and granted & wanted == wanted
end

local fn build_permissions()
	return { combine = combine, any = has_any, all = has_all }
end

local fn build_flags()
	return {
		combine = combine,
		any = has_any,
		all = has_all,
		with = |bits, ...| -> (bits or 0) | combine(...),
		without = |bits, ...| -> (bits or 0) & ~combine(...),
	}
end

local fn name_part(value)
	if math.type(value) == "integer" then
		return $"#{value}"
	elseif type(value) != "string" then
		error("astral.names.make: a part is a text or a whole number, not " .. type(value), 3)
	end
	return (value:gsub("[%%:]", { ["%"] = "%25", [":"] = "%3A" }):gsub("^#", "%%23"))
end

local NAME_LETTERS = { ["%25"] = "%", ["%3A"] = ":", ["%23"] = "#" }

local fn read_part(part)
	if part:sub(1, 1) == "#" then
		return math.tointeger(tonumber(part:sub(2)))
	end
	return (part:gsub("%%%x%x", NAME_LETTERS))
end

local fn build_names()
	local names = {}
	fn names.make(kind, ...)
		if type(kind) != "string" or not kind:find("^[%w_.-]+$") then
			error("astral.names.make: a kind has only letters, digits, dots, dashes and underscores", 2)
		end
		local parts = { kind, ... }
		for index = 2, select("#", ...) + 1 do
			parts[index] = name_part(parts[index])
		end
		return table.concat(parts, ":")
	end
	fn names.kind(name)
		return type(name) == "string" and name:match("^[^:]*") or nil
	end
	fn names.read(name, kind)
		if names.kind(name) != kind then
			return nil
		elseif name == kind then
			return true
		end
		local parts = {}
		for part in name:sub(#kind + 2):gmatch("([^:]*)") do
			parts[#parts + 1] = read_part(part)
		end
		return table.unpack(parts)
	end
	return names
end

local fn build_colors()
	local Color = astral.class("Color")

	local fn channel(value)
		return math.max(0, math.min(255, math.floor(value + 0.5)))
	end

	fn Color:init(argb)
		self.value = math.tointeger(argb) or 0
	end

	fn Color.argb(value)
		return Color.new(value)
	end

	fn Color.rgb(red, green, blue, alpha)
		return Color.new((channel(alpha or 255) << 24) | (channel(red) << 16) | (channel(green) << 8) | channel(blue))
	end

	fn Color.hex(text)
		local digits = tostring(text):gsub("^#", "")
		if #digits == 3 then
			digits = digits:gsub(".", "%0%0")
		end
		if #digits == 6 then
			digits = $"FF{digits}"
		end
		local value = #digits == 8 and tonumber(digits, 16)
		if not value then
			error($"Color.hex: '{tostring(text)}' is not #RGB, #RRGGBB or #AARRGGBB", 2)
		end
		return Color.new(value)
	end

	fn Color.from(value)
		if Color.is(value) then
			return value
		end
		if type(value) == "string" then
			return Color.hex(value)
		end
		return Color.new(value)
	end

	fn Color:channels()
		local value = self.value
		return (value >> 16) & 0xFF, (value >> 8) & 0xFF, value & 0xFF, (value >> 24) & 0xFF
	end

	fn Color:opaque()
		return Color.new(0xFF000000 | (self.value & 0xFFFFFF))
	end

	fn Color:with_alpha(alpha)
		return Color.new((channel(alpha) << 24) | (self.value & 0xFFFFFF))
	end

	fn Color:is_transparent()
		return self.value & 0xFFFFFF == 0
	end

	fn Color:luminance()
		local total = 0
		local red, green, blue = self:channels()
		for index, value in ipairs({ red, green, blue }) do
			local linear = value / 255
			linear = linear <= 0.04045 and linear / 12.92 or ((linear + 0.055) / 1.055) ^ 2.4
			total += linear * ({ 0.2126, 0.7152, 0.0722 })[index]
		end
		return total
	end

	fn Color:describe()
		return string.format("#%08X", self.value & 0xFFFFFFFF)
	end

	Color.__eq = |left, right| -> left.value == right.value

	Color.Black = Color.new(0xFF000000)
	Color.White = Color.new(0xFFFFFFFF)
	Color.Blurple = Color.new(0xFF5865F2)
	Color.Muted = Color.new(0xFF949BA4)

	fn Color.contrasting(backgrounds)
		local white, black = math.huge, math.huge
		for _, background in ipairs(backgrounds) do
			local luminance = Color.from(background):luminance()
			white = math.min(white, 1.05 / (luminance + 0.05))
			black = math.min(black, (luminance + 0.05) / 0.05)
		end
		return black > white and Color.Black or Color.White
	end


	local Pill = astral.class("Pill")

	fn Pill:init(text, options)
		options = options or {}
		self.text = text != nil and tostring(text) or ""
		self.icon = options.icon
		self.tint = options.tint and Color.from(options.tint) or nil
		self.shape = options.shape or astral.Shape.Pill
		self.stops = {}
		for _, stop in ipairs(options.colors or { options.color }) do
			self.stops[#self.stops + 1] = Color.from(stop)
		end
		self.text_color = options.text_color and Color.from(options.text_color) or nil
		self.shines = options.sheen == true
		self.joins = options.joins_badge == true
		self.after_time = options.trailing == true
		self.before_name = options.leading == true
	end

	fn Pill:color(color)
		self.stops = { Color.from(color) }
		return self
	end

	fn Pill:gradient(colors)
		self.stops = {}
		for _, stop in ipairs(colors) do
			self.stops[#self.stops + 1] = Color.from(stop)
		end
		return self
	end

	fn Pill:text_colored(color)
		self.text_color = Color.from(color)
		return self
	end

	fn Pill:shaped(shape)
		self.shape = shape
		return self
	end

	fn Pill:sheen(enabled)
		self.shines = enabled != false
		return self
	end

	fn Pill:joins_badge(enabled)
		self.joins = enabled != false
		return self
	end

	fn Pill:trailing(enabled)
		self.after_time = enabled != false
		return self
	end

	fn Pill:leading(enabled)
		self.before_name = enabled != false
		return self
	end

	fn Pill:on_press(action)
		self.action = action
		return self
	end

	fn Pill:describe()
		return self.text
	end

	fn Pill:build()
		if self.icon then
			return {
				icon = self.icon,
				text = self.text,
				tint = self.tint?.value or nil,
				action = self.action,
				trailing = self.after_time or nil,
				leading = self.before_name or nil,
			}
		end
		if self.shape == astral.Shape.Text then
			return {
				action = self.action,
				text = self.text,
				color = 0,
				text_color = (self.text_color or Color.Muted).value,
				shape = self.shape,
			}
		end
		local stops = #self.stops > 0 and self.stops or { Color.Blurple }
		local built = {
			text = self.text,
			color = stops[1].value,
			text_color = (self.text_color or Color.contrasting(stops)).value,
			shape = self.shape,
			action = self.action,
			sheen = self.shines or nil,
			joins_badge = self.joins or nil,
			trailing = self.after_time or nil,
			leading = self.before_name or nil,
		}
		if #stops >= 2 then
			built.colors = {}
			for index, stop in ipairs(stops) do
				built.colors[index] = stop.value
			end
		end
		return built
	end

	return Color, Pill
end

local BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
local fn add_query(parts, name, value)
	if type(value) == "table" then
		for _, item in ipairs(value) do
			add_query(parts, name, item)
		end
		return
	end
	parts[#parts + 1] = $"{url.encode(tostring(name))}={url.encode(tostring(value))}"
end

if astral.net then
	fn astral.net.url(address, query)
		local before, fragment = address:match("^([^#]*)(.*)$")
		local names, parts = {}, {}
		for name in pairs(query) do
			names[#names + 1] = name
		end
		table.sort(names, |a, b| -> tostring(a) < tostring(b))
		for _, name in ipairs(names) do
			add_query(parts, name, query[name])
		end
		if #parts == 0 then
			return address
		end
		local joint = before:find("?", 1, true) == nil and "?" or before:match("[?&]$") and "" or "&"
		return before .. joint .. table.concat(parts, "&") .. fragment
	end
end

local BASE64_VALUES = {}
for index = 1, #BASE64_ALPHABET do
	BASE64_VALUES[BASE64_ALPHABET:byte(index)] = index - 1
end
BASE64_VALUES[("-"):byte()] = 62
BASE64_VALUES[("_"):byte()] = 63

astral.base64 = astral.base64
	or {
		encode = fn(text)
			local out = {}
			for index = 1, #text, 3 do
				local a, b, c = text:byte(index, index + 2)
				local value = (a << 16) | ((b or 0) << 8) | (c or 0)
				out[#out + 1] = BASE64_ALPHABET:sub((value >> 18) + 1, (value >> 18) + 1)
					.. BASE64_ALPHABET:sub(((value >> 12) & 63) + 1, ((value >> 12) & 63) + 1)
					.. (b and BASE64_ALPHABET:sub(((value >> 6) & 63) + 1, ((value >> 6) & 63) + 1) or "=")
					.. (c and BASE64_ALPHABET:sub((value & 63) + 1, (value & 63) + 1) or "=")
			end
			return table.concat(out)
		end,
		decode = fn(text)
			if type(text) != "string" then
				return nil
			end
			local out, bits, count = {}, 0, 0
			for index = 1, #text do
				local byte = text:byte(index)
				local value = BASE64_VALUES[byte]
				if value then
					bits = (bits << 6) | value
					count += 6
					if count >= 8 then
						count -= 8
						out[#out + 1] = string.char((bits >> count) & 255)
					end
				elseif byte != 61 and byte != 10 and byte != 13 then
					return nil
				end
			end
			return table.concat(out)
		end,
	}

local DISCORD_EPOCH = 1420070400000
local SNOWFLAKE_TIME_SHIFT = 22

local fn snowflake_integer(id)
	local value = math.tointeger(tonumber(id))
	if not value or value < 0 then
		return nil
	end
	return value
end

local awaiting = setmetatable({}, { __mode = "k" })
local tasks = setmetatable({}, { __mode = "k" })
local owners = setmetatable({}, { __mode = "k" })

local fn close_task(task)
	awaiting[task] = nil
	local owner = owners[task]
	if owner then
		owner.tasks[task] = nil
	end
	local closed, failure = coroutine.close(task)
	if not closed then
		astral.time.after(0, || -> error(failure, 0))
	end
end

local resume_task

local fn step_task(task, ...)
	local ok, failure = coroutine.resume(task, ...)
	local owner = owners[task]
	if coroutine.status(task) != "suspended" then
		if owner then
			owner.tasks[task] = nil
		end
	elseif owner?.cancelled then
		close_task(task)
	elseif not awaiting[task] then
		astral.time.after(0, || -> resume_task(task))
	end
	if not ok then
		error(failure, 0)
	end
end

fn resume_task(task, ...)
	if coroutine.status(task) == "dead" then
		return
	end
	local ok, failure = pcall(step_task, task, ...)
	if not ok then
		local owner = owners[task]
		if owner?.is_scope then
			owner.cancel()
		end
		error(failure, 0)
	end
end

local fn begin_task(task, owner, ...)
	tasks[task] = true
	if owner then
		owner.started += 1
		owner.tasks[task] = owner.started
		owners[task] = owner
	end
	local outer = native.enter_task()
	local ok, failure = pcall(step_task, task, ...)
	native.leave_task(outer)
	if not ok then
		error(failure, 0)
	end
	return task
end

local fn start_task(owner, func, ...)
	local task = coroutine.create(func)
	native.mark_task(task)
	return begin_task(task, owner, ...)
end

local waiting_hooks = setmetatable({}, { __mode = "v" })

local fn end_waiting(hook)
	if waiting_hooks[hook.id] != hook then
		return
	end
	waiting_hooks[hook.id] = nil
	if not hook.returned then
		native.fail_held(hook.id)
	elseif hook.answer != astral.net.HOLD then
		astral.net.release(hook.id, type(hook.answer) == "table" and hook.answer or nil)
	end
end

fn may_wait(ask, is_expiry)
	if type(ask) != "function" then
		return ask
	end
	return fn(request, ...)
		local hook = { id = request.id, returned = false }
		local earlier = waiting_hooks[hook.id]
		if earlier then
			waiting_hooks[hook.id] = nil
		end
		local task = coroutine.create(fn(...)
			defer
				end_waiting(hook)
			end
			hook.answer = ask(request, ...)
			hook.returned = true
		end)
		begin_task(task, nil, ...)
		if not hook.returned then
			waiting_hooks[hook.id] = hook
			return astral.net.HOLD
		elseif is_expiry and hook.answer == astral.net.HOLD then
			waiting_hooks[hook.id] = earlier
		end
		return hook.answer
	end
end

local NEVER_WAITS = { cancelled = true, tasks = {}, started = 0 }

local fn answer_now(ask, ...)
	local answer
	local task = coroutine.create(fn(...)
		answer = ask(...)
	end)
	begin_task(task, NEVER_WAITS, ...)
	return answer
end

fn astral.async(func, ...)
	return start_task(nil, func, ...)
end

local fn close_owned(owner)
	local open = {}
	for task in pairs(owner.tasks) do
		if coroutine.status(task) == "suspended" then
			open[#open + 1] = task
		end
	end
	table.sort(open, |left, right| -> owner.tasks[left] > owner.tasks[right])
	for _, task in ipairs(open) do
		if coroutine.status(task) == "suspended" then
			close_task(task)
		end
	end
end

fn astral._close_tasks()
	local problem
	for task in pairs(tasks) do
		if coroutine.status(task) == "suspended" then
			local closed, failure = coroutine.close(task)
			if not closed then
				problem = problem or failure
			end
		end
	end
	if problem != nil then
		error(problem, 0)
	end
end

astral.task = {}

fn astral.task.yield()
	local _, main = coroutine.running()
	if main then
		error("astral.task.yield: call it inside astral.async", 2)
	end
	coroutine.yield()
end

local fn owning_group(is_scope)
	local group = { cancelled = false }
	local owner = { cancelled = false, is_scope = is_scope, tasks = {}, started = 0 }
	local cancels = {}
	local added = 0

	local fn keep(cancel)
		added += 1
		cancels[added] = cancel
		return added
	end

	local fn guarded(callback)
		return fn(...)
			if not group.cancelled then
				return callback(...)
			end
		end
	end

	local fn once(start, callback, cancel)
		local place
		local handle = start(guarded(fn(...)
			if place then
				cancels[place] = nil
			end
			return callback(...)
		end))
		if group.cancelled then
			cancel(handle)
		else
			place = keep(|| -> cancel(handle))
		end
		return handle
	end

	fn group:add(cancel)
		if self.cancelled then
			cancel()
		else
			keep(cancel)
		end
		return cancel
	end

	fn group:own(registration)
		self:add(|| -> registration:remove())
		return registration
	end

	fn group:after(delay_ms, callback)
		return once(|run| -> astral.time.after(delay_ms, run), callback, astral.time.cancel)
	end

	fn group:every(interval_ms, callback)
		local timer = astral.time.every(interval_ms, guarded(callback))
		self:add(|| -> astral.time.cancel(timer))
		return timer
	end

	fn group:request(options, callback)
		return once(|run| -> astral.net.request(options, run), callback, astral.net.cancel)
	end

	fn group:discord(options, callback)
		return astral.discord.request(options, guarded(callback))
	end

	fn group:on(event, callback, types)
		local subscription = astral.events.on(event, guarded(callback), types)
		self:add(|| -> astral.events.off(subscription))
		return subscription
	end

	fn group:listen(topic, callback)
		local subscription = astral.bus.on(topic, guarded(callback))
		self:add(|| -> astral.bus.off(subscription))
		return subscription
	end

	fn group:tap(module, callback)
		local tap = astral.events.tap(module, guarded(callback))
		self:add(|| -> astral.events.untap(tap))
		return tap
	end

	fn group:worker(work, arguments, callback)
		return astral.worker.run(work, arguments, guarded(callback))
	end

	fn group:async(func, ...)
		return start_task(owner, guarded(func), ...)
	end

	fn group:scope(func, ...)
		local child = astral.task.scope(func, ...)
		self:add(|| -> child:cancel())
		return child
	end

	fn owner.cancel()
		if owner.cancelled then
			return
		end
		owner.cancelled = true
		group.cancelled = true
		local places = {}
		for place in pairs(cancels) do
			places[#places + 1] = place
		end
		table.sort(places, |left, right| -> left > right)
		for _, place in ipairs(places) do
			pcall(cancels[place])
		end
		cancels = {}
		close_owned(owner)
	end

	fn group:cancel()
		owner.cancel()
	end

	return group
end

fn astral.task.group()
	return owning_group(false)
end

fn astral.task.scope(func, ...)
	local group = owning_group(true)
	local ok, failure = pcall(group.async, group, func, group, ...)
	if not ok then
		group:cancel()
		error(failure, 2)
	end
	return group
end

fn astral.await(start, ...)
	local task, main = coroutine.running()
	if main then
		error("astral.await: call it inside astral.async", 2)
	end
	if owners[task]?.cancelled then
		coroutine.yield()
	end
	local finished, waiting, results = false, false, nil
	local arguments = table.pack(...)
	arguments.n += 1
	arguments[arguments.n] = fn(...received)
		if finished then
			return
		end
		finished = true
		results = received
		if waiting then
			awaiting[task] = nil
			resume_task(task)
		end
	end
	start(table.unpack(arguments, 1, arguments.n))
	if not finished then
		waiting = true
		awaiting[task] = true
		if tasks[task] then
			native.mark_task(task)
		end
		coroutine.yield()
	end
	return table.unpack(results, 1, results.n)
end

fn astral.ui.haptic_pattern(steps)
	local delay = 0
	for _, step in ipairs(steps) do
		if type(step) == "number" then
			delay += math.max(0, step)
		elseif delay == 0 then
			astral.ui.haptic(step)
		else
			local strength = step
			astral.time.after(delay, fn()
				astral.ui.haptic(strength)
			end)
		end
	end
end

fn astral.sleep(milliseconds)
	astral.await(astral.time.after, milliseconds)
end

local fn build_snowflake()
	local snowflake = {
		EPOCH = DISCORD_EPOCH,
		timestamp = fn(id)
			local value = snowflake_integer(id)
			return value and (value >> SNOWFLAKE_TIME_SHIFT) + DISCORD_EPOCH or nil
		end,
		from_time = fn(milliseconds)
			local value = math.tointeger(milliseconds)
			if not value or value < DISCORD_EPOCH then
				return nil
			end
			return tostring((value - DISCORD_EPOCH) << SNOWFLAKE_TIME_SHIFT)
		end,
		is_valid = |id| -> type(id) == "string" and id:match("^%d+$") != nil and snowflake_integer(id) != nil,
		compare = fn(left, right)
			local a, b = snowflake_integer(left), snowflake_integer(right)
			if not a or not b then
				return nil
			end
			return a < b and -1 or (a > b and 1 or 0)
		end,
	}
	return snowflake
end

local CDN = "https://cdn.discordapp.com"
local DEFAULT_AVATAR_COUNT = 6
local LEGACY_DEFAULT_AVATAR_COUNT = 5

local fn default_avatar_index(user)
	local discriminator = tonumber(user.discriminator)
	if discriminator and discriminator > 0 then
		return discriminator % LEGACY_DEFAULT_AVATAR_COUNT
	end
	local id = snowflake_integer(user.id) or 0
	return (id >> SNOWFLAKE_TIME_SHIFT) % DEFAULT_AVATAR_COUNT
end

local fn avatar_query(hash, options)
	local animated = options.animated and hash:sub(1, 2) == "a_"
	local format = options.format or (animated and "gif" or "webp")
	return $"{format}?size={options.size or 128}"
end

local fn member_avatar(user, options)
	local member = options.member
	if member == nil and options.guild then
		local ok, found = pcall(astral.discord.member, options.guild, user.id)
		member = ok and found or nil
	end
	local hash = type(member) == "table" and member.avatar
	if options.guild and type(hash) == "string" and hash != "" then
		return $"{CDN}/guilds/{options.guild}/users/{user.id}/avatars/{hash}.{avatar_query(hash, options)}"
	end
	return nil
end

fn astral.discord.avatar_url(user, options)
	options = options or {}
	if type(user) != "table" or user.id == nil then
		return nil
	end
	local member_url = member_avatar(user, options)
	if member_url then
		return member_url
	end
	if type(user.avatar) == "string" and user.avatar != "" then
		return $"{CDN}/avatars/{user.id}/{user.avatar}.{avatar_query(user.avatar, options)}"
	end
	return $"{CDN}/embed/avatars/{default_avatar_index(user)}.png"
end

local EMOJI_FORMATS = { [true] = "gif", [false] = "webp" }
local STICKER_LOTTIE, STICKER_GIF = 3, 4

local fn hashed_picture(folder, target, hash, options)
	if type(hash) != "string" or hash == "" then
		return nil
	end
	return $"{CDN}/{folder}/{target.id}/{hash}.{avatar_query(hash, options)}"
end

local fn sticker_picture(target, options)
	local size = options.size or 160
	if target.format_type == STICKER_LOTTIE then
		return $"{CDN}/stickers/{target.id}.json"
	elseif target.format_type == STICKER_GIF then
		return $"https://media.discordapp.net/stickers/{target.id}.gif?size={size}"
	end
	return $"https://media.discordapp.net/stickers/{target.id}.{options.format or "png"}?size={size}"
end

local PICTURES = {
	avatar = |target, options| -> astral.discord.avatar_url(target, options),
	banner = fn(target, options)
		local member = options.member?.banner
		if options.guild and type(member) == "string" and member != "" then
			return $"{CDN}/guilds/{options.guild}/users/{target.id}/banners/{member}.{avatar_query(member, options)}"
		end
		return hashed_picture("banners", target, target.banner, options)
	end,
	server_icon = |target, options| -> hashed_picture("icons", target, target.icon, options),
	role_icon = |target, options| -> hashed_picture("role-icons", target, target.icon, options),
	emoji = fn(target, options)
		local format = options.format or EMOJI_FORMATS[target.animated == true]
		return $"{CDN}/emojis/{target.id}.{format}?size={options.size or 96}"
	end,
	sticker = sticker_picture,
	decoration = |target, options| -> target.asset
		and $"{CDN}/avatar-decoration-presets/{target.asset}.png?size={options.size or 96}&passthrough={options.animated and "true" or "false"}"
		or nil,
	server_tag = |target, options| -> target.identity_guild_id
		and target.badge
		and $"{CDN}/guild-tag-badges/{target.identity_guild_id}/{target.badge}.png?size={options.size or 32}"
		or nil,
}
local NAMELESS_PICTURES = { decoration = true, server_tag = true }

fn astral.discord.image_url(kind, target, options)
	local build = PICTURES[kind]
	if not build then
		error("astral.discord.image_url: unknown kind of picture " .. tostring(kind), 2)
	end
	if type(target) == "string" then
		target = { id = target }
	end
	if type(target) != "table" or (target.id == nil and not NAMELESS_PICTURES[kind]) then
		return nil
	end
	return build(target, options or {})
end

local fn has_my_role(message, guild_id)
	local roles = message.mention_roles
	if type(roles) != "table" or #roles == 0 or not guild_id then
		return false
	end
	local me = astral.discord.member(guild_id, astral.discord.me())
	for _, role in ipairs(me?.roles or {}) do
		if table.contains(roles, role) then
			return true
		end
	end
	return false
end

fn astral.discord.mentions_me(message, options)
	if message.mentioned != nil then
		return message.mentioned or message.role_mentioned or (options?.everyone and message.everyone) or false
	end
	local me = astral.discord.me()
	for _, mention in ipairs(message.mentions or {}) do
		if mention.id == me then
			return true
		end
	end
	return (options?.everyone and message.mention_everyone == true) or has_my_role(message, message.guild_id or options?.guild_id)
end

local fn mentioned_name(message, id)
	for _, user in ipairs(message.mentions or {}) do
		if user.id == id then
			return user.member?.nick or user.global_name or user.username
		end
	end
	return nil
end

fn astral.discord.readable(message, options)
	local guild_id = message.guild_id or options?.guild_id
	local roles = guild_id and astral.discord.guild(guild_id)?.roles or {}
	local channel_name = |id| -> guild_id and astral.discord.stored("channels", $"{guild_id}:{id}")?.name
	return (
		tostring(message.content or "")
			:gsub("<@!?(%d+)>", |id| -> "@" .. (mentioned_name(message, id) or options?.user or "unknown-user"))
			:gsub("<@&(%d+)>", |id| -> "@" .. (roles[id]?.name or options?.role or "unknown-role"))
			:gsub("<#(%d+)>", |id| -> "#" .. (channel_name(id) or options?.channel or "unknown"))
			:gsub("<a?(:[%w_]+:)%d+>", "%1")
			:gsub("<(/[^:>]+):%d+>", "%1")
			:gsub("<t:(%-?%d+):?%a?>", |seconds| -> astral.i18n.date(tonumber(seconds) * 1000, { time = true }))
	)
end

local LOOKUP_CAPACITY = 500
local LOOKUP_GATHER_MS = 50
local LOOKUP_RETRY_MS = 30000
local LOOKUP_LONGEST_PAUSE_MS = 600000
local LOOKUP_ATTEMPTS = 5

local fn asked_pause(response)
	if type(response) != "table" then
		return nil
	end
	local headers = type(response.headers) == "table" and response.headers or {}
	local body = type(response.json) == "table" and response.json or {}
	local seconds = tonumber(body.retry_after) or tonumber(headers["retry-after"] or headers["Retry-After"])
	return seconds and math.max(0, math.min(math.ceil(seconds * 1000), LOOKUP_LONGEST_PAUSE_MS))
end

local PAGES_MOST = 100
local PAGES_ATTEMPTS = 4

if astral.net then
	fn astral.net.pages(options)
		local send = options.send or (options.discord and astral.discord.request) or astral.net.request
		local most = options.most or PAGES_MOST
		local seen, count, attempts = {}, 0, 0
		local ended, waiting = false, nil
		local load

		local fn finish(problem)
			if ended then
				return
			end
			ended = true
			if options.done then
				options.done(problem)
			end
		end

		local fn follow(cursor, response)
			attempts = 0
			count += 1
			local wants_more = options.page(response, cursor)
			if ended then
				return
			end
			local following = wants_more != false and options.next(response, cursor) or nil
			if following == nil then
				finish()
			elseif seen[following] then
				finish("repeated")
			elseif count >= most then
				finish("limit")
			else
				load(following)
			end
		end

		load = fn(cursor)
			if cursor != nil then
				seen[cursor] = true
			end
			waiting = send(options.request(cursor), fn(response)
				waiting = nil
				if ended then
					return
				end
				local status = response.status or 0
				if response.ok then
					follow(cursor, response)
				elseif (status == 429 or status >= 500) and attempts < PAGES_ATTEMPTS then
					attempts += 1
					astral.time.after(asked_pause(response) or 1000 * 2 ^ attempts // 1, fn()
						if not ended then
							load(cursor)
						end
					end)
				else
					finish("failed")
				end
			end)
		end

		load(options.first)

		return {
			cancel = fn()
				ended = true
				if waiting and not options.discord and not options.send then
					astral.net.cancel(waiting)
				end
			end,
		}
	end
end

local FETCH_KEPT = 200
local FETCH_KEEP_MS = 300000
local FETCH_FAILED_MS = 30000
local FETCH_SPACING_MS = 200
local FETCH_AT_ONCE = 2
local FETCH_WAITING = 100
local FETCH_ATTEMPTS = 3
local STATUS_BAD_REQUEST = 400
local STATUS_FORBIDDEN = 403
local STATUS_NOT_FOUND = 404
local STATUS_SLOW_DOWN = 429
local STATUS_SERVER_ERROR = 500

local fn fetched_record(response, id)
	local found = type(response.json) == "table" and response.json or nil
	return found?.id == id and found or nil
end

local DIRECT_MESSAGE, GROUP_MESSAGE = 1, 3
local PRIVATE_CHANNELS = { [DIRECT_MESSAGE] = true, [GROUP_MESSAGE] = true }

local FETCH_KINDS = {
	message = {
		ids = |target| -> type(target) == "table" and { target.channel_id, target.message_id } or {},
		stored = |channel, message| -> astral.discord.raw_message(channel, message),
		path = |channel, message| -> $"/channels/{channel}/messages?around={message}&limit=1",
		read = fn(response, _, message)
			local list = response.json
			return type(list) == "table" and list[1]?.id == message and list[1] or nil
		end,
	},
	user = {
		ids = |id| -> { id },
		stored = |id| -> astral.discord.stored("users", id),
		path = |id| -> $"/users/{id}",
		read = fetched_record,
	},
	channel = {
		ids = |id| -> { id },
		stored = fn(id)
			local channel = astral.discord.stored("channels", id)
			local names_people = type(channel?.recipients) == "table" and type(channel.recipients[1]) == "table"
			return channel and (not PRIVATE_CHANNELS[channel.type] or names_people) and channel or nil
		end,
		path = |id| -> $"/channels/{id}",
		read = fetched_record,
	},
}
FETCH_KINDS.events = {
	ids = |id| -> { id },
	stored = || -> nil,
	path = |id| -> $"/guilds/{id}/scheduled-events?with_user_count=true",
	read = |response| -> type(response.json) == "table" and response.json or nil,
}
FETCH_KINDS.message.count, FETCH_KINDS.user.count, FETCH_KINDS.channel.count = 2, 1, 1
FETCH_KINDS.events.count = 1

local fn fetch_ids(kind, target)
	local ids = kind.ids(target)
	for index = 1, kind.count do
		if type(ids[index]) != "string" or not ids[index]:match("^%d+$") then
			return nil
		end
	end
	return ids
end

local fn build_fetch()
	local answers = astral.cache.lru(FETCH_KEPT)
	local entries, queue = {}, {}
	local running, paused = 0, false
	local pump

	local fn is_current(answer)
		return answer != nil and astral.time.now_ms() <= answer.expires
	end

	local fn finish(entry, record, problem)
		entries[entry.key] = nil
		answers:set(entry.key, {
			record = record,
			problem = problem,
			expires = astral.time.now_ms() + (problem == "failed" and FETCH_FAILED_MS or FETCH_KEEP_MS),
		})
		for _, callback in ipairs(entry.callbacks) do
			local called, failure = pcall(callback, record, problem)
			if not called then
				astral.log(tostring(failure))
			end
		end
		if entry.draws and record then
			astral.ui.refresh()
		end
	end

	local fn pause(delay)
		paused = true
		astral.time.after(delay, fn()
			paused = false
			pump()
		end)
	end

	local fn settle(entry, response)
		local record = response.ok and entry.kind.read(response, table.unpack(entry.ids)) or nil
		local status = response.status or 0
		entry.attempts += 1
		if record then
			finish(entry, record)
		elseif response.ok or status == STATUS_BAD_REQUEST or status == STATUS_FORBIDDEN or status == STATUS_NOT_FOUND then
			finish(entry, nil, "missing")
		elseif (status == STATUS_SLOW_DOWN or status >= STATUS_SERVER_ERROR) and entry.attempts < FETCH_ATTEMPTS then
			table.insert(queue, 1, entry)
			if not paused then
				pause(asked_pause(response) or FETCH_SPACING_MS * 2 ^ entry.attempts // 1)
			end
		else
			finish(entry, nil, "failed")
		end
	end

	local fn start(entry)
		running += 1
		local sent, failure = pcall(astral.discord.request, { path = entry.kind.path(table.unpack(entry.ids)) }, fn(response)
			settle(entry, response)
			astral.time.after(FETCH_SPACING_MS, fn()
				running -= 1
				pump()
			end)
		end)
		if not sent then
			running -= 1
			astral.log(tostring(failure))
			finish(entry, nil, "failed")
		end
	end

	pump = fn()
		while #queue > 0 and running < FETCH_AT_ONCE and not paused do
			start(table.remove(queue, 1))
		end
	end

	return fn(kind, target, callback, options)
		local reads = FETCH_KINDS[kind]
		if not reads then
			error("astral.discord.fetch: kind is message, user, channel or events", 2)
		end
		local ids = fetch_ids(reads, target)
		if not ids then
			error($"astral.discord.fetch: a {kind} needs its ids", 2)
		end
		local key = kind .. ":" .. table.concat(ids, ":")
		local stored = not options?.fresh and reads.stored(table.unpack(ids)) or nil
		if stored == nil then
			local entry = entries[key]
			local answer = answers:get(key)
			if not options?.fresh and is_current(answer) then
				stored = answer.record or false
				if callback then
					callback(answer.record, answer.problem)
				end
				return stored
			end
			if not entry then
				if #queue >= FETCH_WAITING then
					if callback then
						callback(nil, "busy")
					end
					return nil
				end
				entry = { key = key, kind = reads, ids = ids, callbacks = {}, attempts = 0 }
				entries[key] = entry
				queue[#queue + 1] = entry
			end
			if callback then
				entry.callbacks[#entry.callbacks + 1] = callback
			else
				entry.draws = true
			end
			pump()
			return not callback and answer?.record or nil
		end
		if callback then
			callback(stored)
		end
		return stored
	end
end

local fetch_record

fn astral.discord.fetch(kind, target, callback, options)
	native.needs_discord_api()
	fetch_record = fetch_record or build_fetch()
	return fetch_record(kind, target, callback, options)
end

local SYNCED_SETTINGS = { preferences = 1, frecency = 2 }

local fn synced_settings_path(group)
	local number = SYNCED_SETTINGS[group]
	if not number then
		error("synced settings are \"preferences\" or \"frecency\"", 3)
	end
	return $"/users/@me/settings-proto/{number}"
end

local fn packed_settings(response)
	local packed = response.ok and type(response.json) == "table" and response.json.settings
	return type(packed) == "string" and packed or nil
end

local fn unpacked_settings(group, packed)
	local read, settings = pcall(native.read_synced_settings, group, packed)
	return read and settings or nil
end

fn astral.discord.synced_settings(group, callback)
	native.needs_discord_api()
	astral.discord.request({ path = synced_settings_path(group) }, fn(response)
		local packed = packed_settings(response)
		local settings = packed and unpacked_settings(group, packed)
		callback(settings, not settings and "failed" or nil)
	end)
end

local synced_saves, saving_settings = {}, false

local fn next_synced_save()
	local save = table.remove(synced_saves, 1)
	saving_settings = save != nil
	if not save then
		return
	end
	local fn finish(settings, problem)
		if save.callback then
			local called, failure = pcall(save.callback, settings, problem)
			if not called then
				astral.log(tostring(failure))
			end
		end
		next_synced_save()
	end
	local fn changed_body(packed, settings)
		if save.change(settings) == false then
			return nil
		end
		return native.change_synced_settings(save.group, packed, settings)
	end
	astral.discord.request({ path = save.path }, fn(response)
		local packed = packed_settings(response)
		local settings = packed and unpacked_settings(save.group, packed)
		if not settings then
			return finish(nil, "failed")
		end
		local made, body = pcall(changed_body, packed, settings)
		if not made then
			astral.log(tostring(body))
			return finish(nil, "failed")
		elseif not body then
			return finish(settings)
		end
		astral.discord.request({ method = "PATCH", path = save.path, body = body }, fn(answer)
			if type(answer.json) == "table" and answer.json.out_of_date then
				return finish(nil, "changed")
			end
			finish(answer.ok and settings or nil, not answer.ok and "failed" or nil)
		end)
	end)
end

fn astral.discord.change_synced_settings(group, change, callback)
	native.needs_discord_api()
	synced_saves[#synced_saves + 1] = {
		group = group,
		path = synced_settings_path(group),
		change = change,
		callback = callback,
	}
	if not saving_settings then
		next_synced_save()
	end
end

local fn build_lookup(new_lru)
	local Lookup = astral.class("Lookup")

	fn Lookup:init(options)
		if type(options) != "table" or type(options.load) != "function" then
			error("astral.cache.lookup: give a load function", 3)
		end
		self.load = options.load
		self.ready = options.ready
		self.batch = options.batch or 1
		self.gather_ms = options.gather_ms or (self.batch > 1 and LOOKUP_GATHER_MS or 0)
		self.spacing_ms = options.spacing_ms or 0
		self.at_once = options.at_once or 1
		self.retry_ms = options.retry_ms or LOOKUP_RETRY_MS
		self.keep_ms = options.keep_ms
		self.answers = new_lru(options.capacity or LOOKUP_CAPACITY)
		self.queue = {}
		self.asked = {}
		self.running = 0
		self.failures = 0
	end

	fn Lookup:peek(key)
		local answer = self.answers:peek(key)
		return answer?.value
	end

	fn Lookup:get(key, row)
		local answer = self.answers:get(key)
		if answer == nil or (self.keep_ms and astral.time.now_ms() - answer.at > self.keep_ms) then
			local entry = self:ask(key)
			if row != nil then
				entry.rows[row] = true
			end
			self:gather()
			answer = self.answers:peek(key)
		end
		return answer?.value
	end

	fn Lookup:wait(key, callback, timeout_ms)
		if self.answers:has(key) then
			return false
		end
		self:ask(key)
		self:gather()
		local entry = self.asked[key]
		if not entry or self.paused then
			return false
		end
		local called = false
		local fn answer(value)
			if not called then
				called = true
				callback(value)
			end
		end
		entry.waiters[#entry.waiters + 1] = answer
		if timeout_ms then
			astral.time.after(timeout_ms, answer)
		end
		return true
	end

	fn Lookup:set(key, value)
		self.answers:set(key, value != nil and { value = value, at = self.keep_ms and astral.time.now_ms() } or nil)
	end

	fn Lookup:ask(key)
		local entry = self.asked[key]
		if not entry then
			entry = { rows = {}, waiters = {}, attempts = 0 }
			self.asked[key] = entry
			self:enqueue(key)
		end
		return entry
	end

	fn Lookup:enqueue(key)
		self.queue[#self.queue + 1] = key
		if #self.queue > self.answers.capacity then
			self:drop(table.remove(self.queue, 1))
		end
	end

	fn Lookup:drop(key)
		local entry = self.asked[key]
		self.asked[key] = nil
		self:tell(entry, nil)
	end

	fn Lookup:tell(entry, value)
		local waiters = entry.waiters
		entry.waiters = {}
		for _, waiter in ipairs(waiters) do
			waiter(value)
		end
	end

	fn Lookup:gather()
		if self.gather_ms <= 0 then
			self:pump()
		elseif #self.queue > 0 and not self.gathering and not self.paused then
			self.gathering = true
			astral.time.after(self.gather_ms, fn()
				self.gathering = false
				self:pump()
			end)
		end
	end

	fn Lookup:pump()
		while #self.queue > 0 and self.running < self.at_once and not self.paused and not self.gathering do
			self:start(self:next_keys())
		end
	end

	fn Lookup:next_keys()
		local keys = {}
		while #self.queue > 0 and #keys < self.batch do
			keys[#keys + 1] = table.remove(self.queue, 1)
		end
		return keys
	end

	fn Lookup:start(keys)
		self.running += 1
		local settled = false
		local fn done(found, response)
			if settled then
				return
			end
			settled = true
			if type(found) == "table" then
				self:answer(keys, found)
			else
				self:fail(keys, response)
			end
			self:rest()
		end
		local loaded, problem = pcall(self.load, keys, done)
		if not loaded then
			astral.log(tostring(problem))
			done(nil)
		end
	end

	fn Lookup:rest()
		local fn finish()
			self.running -= 1
			self:pump()
		end
		if self.spacing_ms > 0 then
			astral.time.after(self.spacing_ms, finish)
		else
			finish()
		end
	end

	fn Lookup:answer(keys, found)
		self.failures = 0
		local hits, rows, seen = {}, {}, {}
		for _, key in ipairs(keys) do
			local entry = self.asked[key]
			local value = found[key] or false
			self.asked[key] = nil
			self:set(key, value)
			if value then
				hits[#hits + 1] = key
				for row in entry.rows do
					if not seen[row] then
						seen[row] = true
						rows[#rows + 1] = row
					end
				end
			end
			self:tell(entry, value)
		end
		if #hits > 0 and self.ready then
			self.ready(hits, rows)
		end
	end

	fn Lookup:fail(keys, response)
		self:pause(asked_pause(response))
		for _, key in ipairs(keys) do
			local entry = self.asked[key]
			entry.attempts += 1
			if entry.attempts < LOOKUP_ATTEMPTS then
				self:tell(entry, nil)
				self:enqueue(key)
			else
				self:drop(key)
			end
		end
	end

	fn Lookup:pause(asked)
		if self.paused then
			return
		end
		self.paused = true
		self.failures += 1
		local backoff = math.min(self.retry_ms * 2 ^ (self.failures - 1), LOOKUP_LONGEST_PAUSE_MS)
		astral.time.after(asked or math.tointeger(backoff) or LOOKUP_LONGEST_PAUSE_MS, fn()
			self.paused = false
			self:pump()
		end)
	end

	return |options| -> Lookup.new(options)
end

local fn build_cache()
	local fn unlink(entry)
		entry.newer.older = entry.older
		entry.older.newer = entry.newer
	end

	local fn link_newest(cache, entry)
		entry.older = cache.head
		entry.newer = cache.head.newer
		cache.head.newer.older = entry
		cache.head.newer = entry
	end

	local Lru = astral.class("LruCache")

	fn Lru:init(capacity)
		assert(math.type(capacity) == "integer" and capacity > 0, "astral.cache.lru: capacity must be a positive integer")
		self.capacity = capacity
		self.entries = {}
		self.count = 0
		self.head = {}
		self.tail = {}
		self.head.newer = self.tail
		self.tail.older = self.head
	end

	fn Lru:get(key)
		local entry = self.entries[key]
		if not entry then
			return nil
		end
		unlink(entry)
		link_newest(self, entry)
		return entry.value
	end

	fn Lru:peek(key)
		local entry = self.entries[key]
		return entry?.value
	end

	fn Lru:has(key)
		return self.entries[key] != nil
	end

	fn Lru:set(key, value)
		if value == nil then
			return self:delete(key)
		end
		local entry = self.entries[key]
		if entry then
			entry.value = value
			unlink(entry)
			link_newest(self, entry)
			return
		end
		entry = { key = key, value = value }
		self.entries[key] = entry
		link_newest(self, entry)
		self.count += 1
		if self.count > self.capacity then
			local oldest = self.tail.older
			unlink(oldest)
			self.entries[oldest.key] = nil
			self.count -= 1
		end
	end

	fn Lru:delete(key)
		local entry = self.entries[key]
		if not entry then
			return
		end
		unlink(entry)
		self.entries[key] = nil
		self.count -= 1
	end

	fn Lru:size()
		return self.count
	end

	fn Lru:clear()
		self.entries = {}
		self.count = 0
		self.head.newer = self.tail
		self.tail.older = self.head
	end

	local cache = {
		lru = |capacity| -> Lru.new(capacity),
		lookup = build_lookup(Lru.new),
	}
	return cache
end

local DEFAULT_TEXT_SIZE = 16
local LINE_HEIGHT = 1.25
local DEFAULT_ICON_SIZE = 24

local fn edges(value)
	if type(value) == "number" then
		return value, value, value, value
	end
	if type(value) == "table" and #value == 4 then
		return value[1], value[2], value[3], value[4]
	end
	return 0, 0, 0, 0
end

local fn measure_text(node)
	local size = node.size or DEFAULT_TEXT_SIZE
	local text = tostring(node.text or "")
	local widest = 0
	local lines = 0
	for line in (text .. "\n"):gmatch("(.-)\n") do
		widest = math.max(widest, astral.ui.text_width(line, size, node.bold and 600 or 400) or 0)
		lines += 1
	end
	if node.max_lines then
		lines = math.min(lines, node.max_lines)
	end
	return widest, lines * (node.line_height or size * LINE_HEIGHT)
end

local measure_node

local fn measure_children(node)
	local row = node.row == true
	local width, height = 0, 0
	for _, child in ipairs(node.children or {}) do
		if not child.absolute then
			local child_width, child_height = measure_node(child)
			if row then
				width += child_width
				height = math.max(height, child_height)
			else
				width = math.max(width, child_width)
				height += child_height
			end
		end
	end
	return width, height
end

measure_node = fn(node)
	local width, height
	if node.type == "text" then
		width, height = measure_text(node)
	elseif node.type == "image" or node.type == "player" or node.type == "lottie" then
		width, height = DEFAULT_ICON_SIZE, DEFAULT_ICON_SIZE
	else
		width, height = measure_children(node)
		local left, top, right, bottom = edges(node.padding)
		width += left + right
		height += top + bottom
	end
	width = node.width or width
	height = node.height or height
	local left, top, right, bottom = edges(node.margin)
	return width + left + right, height + top + bottom
end

astral.ui.measure = fn(node)
	if type(node) ~= "table" then
		error("astral.ui.measure: expected an insert node table", 2)
	end
	local width, height = measure_node(node)
	return { width = width, height = height, fills_width = node.fill == true, fills_height = node.fill_height == true }
end

local fn build_list()
	local list = {
		map = fn(items, transform)
			local result = {}
			for index, item in ipairs(items) do
				result[index] = transform(item, index)
			end
			return result
		end,
		filter = fn(items, keep)
			local result = {}
			for index, item in ipairs(items) do
				if keep(item, index) then
					result[#result + 1] = item
				end
			end
			return result
		end,
		find = fn(items, matches)
			for index, item in ipairs(items) do
				if matches(item, index) then
					return item, index
				end
			end
			return nil
		end,
		contains = fn(items, wanted)
			for _, item in ipairs(items) do
				if item == wanted then
					return true
				end
			end
			return false
		end,
		push_unique = fn(items, item)
			for _, existing in ipairs(items) do
				if existing == item then
					return items
				end
			end
			items[#items + 1] = item
			return items
		end,
	}
	return list
end

local fn colors(wanted)
	local color_type, pill_type = build_colors()
	rawset(astral, "Color", color_type)
	rawset(astral, "Pill", pill_type)
	return wanted == "Pill" and pill_type or color_type
end

lazy_namespaces = {
	Color = || -> colors("Color"),
	Pill = || -> colors("Pill"),
	Permission = || -> astral.enum("Permission", permission_members),
	permissions = build_permissions,
	flags = build_flags,
	names = build_names,
	snowflake = build_snowflake,
	cache = build_cache,
	list = build_list,
}

local values = {}
local listeners = {}

astral.settings.values = values

fn astral.settings.get(key, fallback)
	local value = native.get(key)
	if value == nil then
		value = values[key]
	end
	if value == nil then
		return fallback
	end
	return value
end

fn astral.settings.switch(key, title, default, options)
	values[key] = native.switch(key, title, default, options)
	return values[key]
end

fn astral.settings.choice(key, title, choices, default, options)
	values[key] = native.choice(key, title, choices, default, options)
	return values[key]
end

fn astral.settings.number(key, title, options)
	values[key] = native.number(key, title, options)
	return values[key]
end

fn astral.settings.text(key, title, default, options)
	values[key] = native.text(key, title, default, options)
	return values[key]
end

fn astral.settings.color(key, title, default, options)
	local merged = { color = true }
	for name, value in options or {} do
		merged[name] = value
	end
	values[key] = native.text(key, title, default or "", merged)
	return values[key]
end

fn astral.settings.entities(key, title, kind, options)
	local merged = { entities = kind, max_length = 8192 }
	for name, value in options or {} do
		merged[name] = value
	end
	values[key] = native.text(key, title, "", merged)
	return values[key]
end

local IdList = astral.class("IdList")
local id_lists = {}

fn IdList:init(text)
	self.ids, self.known = {}, {}
	for id in text:gmatch("%d+") do
		if not self.known[id] then
			self.known[id] = true
			self.ids[#self.ids + 1] = id
		end
	end
end

fn IdList:contains(id)
	return id != nil and self.known[tostring(id)] == true
end

IdList.__len = |list| -> #list.ids

fn astral.settings.list(key)
	local list = id_lists[key]
	if not list then
		list = IdList(tostring(astral.settings.get(key, "") or ""))
		id_lists[key] = list
	end
	return list
end

fn astral.settings.button(key, title, callback, options)
	native.button(key, title, callback, options)
end

fn astral.settings.set(key, value)
	local has_exception = native.set(key, value)
	if has_exception then
		return
	end
	id_lists[key] = nil
	if values[key] != nil and values[key] != value then
		astral.on_setting(key, value)
	end
end

fn astral.settings.on_change(key, listener)
	listeners[key] = listeners[key] or {}
	table.insert(listeners[key], listener)
end

fn astral.settings.while_on(keys, func)
	keys = type(keys) == "string" and { keys } or keys
	if type(keys) != "table" or #keys == 0 or type(func) != "function" then
		error("astral.settings.while_on: give a setting's key, or a list of keys, and a function", 2)
	end
	local group
	local is_starting = false

	local fn is_any_on()
		for _, key in ipairs(keys) do
			if astral.settings.get(key) == true then
				return true
			end
		end
		return false
	end

	local fn follow()
		local is_on = is_any_on()
		if is_starting or is_on == (group != nil) then
			return
		elseif not is_on then
			local ended = group
			group = nil
			ended:cancel()
			return
		end
		is_starting = true
		local ok, started = pcall(astral.task.scope, func)
		is_starting = false
		if not ok then
			error(started, 0)
		end
		group = started
		follow()
	end

	for _, key in ipairs(keys) do
		astral.settings.on_change(key, follow)
	end
	follow()
end

if astral.audio?.play then
	local Sound = astral.class("Sound")
	local stop = astral.audio.stop

	fn Sound:init(id)
		self.id = id
	end

	fn Sound:stop()
		stop(self.id)
	end

	local fn with_handle(start)
		return fn(source, options)
			local has_started, id = start(source, options)
			if type(options) == "table" and options.handle then
				return has_started and Sound(id) or nil
			end
			return has_started
		end
	end

	astral.audio.play = with_handle(astral.audio.play)
	astral.audio.notes = with_handle(astral.audio.notes)
	astral.audio.speak = with_handle(astral.audio.speak)
	astral.audio.stop = || -> stop()
end

if astral.score then
	local Score = astral.class("Score")
	local play, stop = astral.score.play, astral.score.stop

	fn Score:init(id)
		self.id = id
	end

	fn Score:stop()
		stop(self.id)
	end

	astral.score.play = fn(cues)
		local id, reason = play(cues)
		if id then
			return Score(id)
		end
		return nil, reason
	end
	astral.score.stop = nil
end

local Section = astral.class("Section")

fn Section:init(title)
	self.title = title
end

fn Section:options(extra)
	local merged = { section = self.title }
	if type(extra) == "table" then
		for name, value in extra do
			merged[name] = value
		end
	else
		merged.subtitle = extra
	end
	return merged
end

fn Section:switch(key, title, default, options)
	return astral.settings.switch(key, title, default, self:options(options))
end

fn Section:button(key, title, callback, options)
	return astral.settings.button(key, title, callback, self:options(options))
end

fn Section:notice(key, title, options)
	return astral.settings.notice(key, title, self:options(options))
end

fn Section:choice(key, title, choices, default, options)
	return astral.settings.choice(key, title, choices, default, self:options(options))
end

fn Section:color(key, title, default, options)
	return astral.settings.color(key, title, default, self:options(options))
end

fn Section:entities(key, title, kind, options)
	return astral.settings.entities(key, title, kind, self:options(options))
end

fn Section:number(key, title, options)
	return astral.settings.number(key, title, self:options(options))
end

fn Section:text(key, title, default, options)
	return astral.settings.text(key, title, default, self:options(options))
end

fn Section:describe()
	return tostring(self.title)
end

fn astral.settings.section(title)
	return Section.new(title)
end

fn astral.settings.option(value, title, subtitle)
	return { value = value, title = title, subtitle = subtitle }
end

local SCHEMA_OPTIONS = { "min", "max", "step", "max_length", "icon", "searchable", "segmented", "tone" }

local fn schema_text(key)
	return key and astral.i18n.t(key) or nil
end

local fn schema_options(entry)
	local options = { subtitle = schema_text(entry.subtitle), section = schema_text(entry.section) }
	for _, name in ipairs(SCHEMA_OPTIONS) do
		options[name] = entry[name]
	end
	return options
end

local fn schema_choices(entry)
	local choices = {}
	for index, choice in ipairs(entry.choices or {}) do
		choices[index] = astral.settings.option(choice.value, schema_text(choice.title), schema_text(choice.subtitle))
	end
	return choices
end

local SCHEMA_ROWS = {
	switch = |entry, title, options| -> astral.settings.switch(entry.key, title, entry.default == true, options),
	choice = |entry, title, options| -> astral.settings.choice(entry.key, title, schema_choices(entry), entry.default, options),
	number = fn(entry, title, options)
		options.default = entry.default
		return astral.settings.number(entry.key, title, options)
	end,
	text = |entry, title, options| -> astral.settings.text(entry.key, title, entry.default or "", options),
	color = |entry, title, options| -> astral.settings.color(entry.key, title, entry.default, options),
	notice = |entry, title, options| -> astral.settings.notice(entry.key, title, options),
}

fn astral.settings.apply_schema(entries)
	for _, entry in ipairs(entries) do
		local row = SCHEMA_ROWS[entry.type]
		if row then
			row(entry, schema_text(entry.title), schema_options(entry))
		end
	end
end

astral.state = {}

fn astral.on_setting(key, value)
	values[key] = value
	id_lists[key] = nil
	for _, listener in ipairs(listeners[key] or {}) do
		listener(value, key)
	end
end

local Node = {}
Node.__index = Node

local fn cached(node, name, load)
	local cache = rawget(node, "_cache")
	if cache[name] == nil then
		cache[name] = load() or false
	end
	return cache[name] or nil
end

fn Node:message()
	return cached(self, "message", || -> self.channel_id and self.message_id and astral.discord.message(self.channel_id, self.message_id))
end

fn Node:guild()
	return cached(self, "guild", || -> self.guild_id and astral.discord.guild(self.guild_id))
end

fn Node:member()
	return cached(self, "member", || -> self.guild_id and self.user_id and astral.discord.member(self.guild_id, self.user_id))
end

fn Node:user()
	return cached(self, "user", || -> self.user_id and astral.discord.user(self.user_id))
end

fn Node:permissions()
	return cached(self, "permissions", fn()
		return self.guild_id
			and self.user_id
			and astral.discord.permissions(self.guild_id, self.user_id, self.channel_id)
	end)
end

fn Node:is_bot()
	local message = self:message()
	return message != nil and message.author != nil and message.author.bot == true
end

local fn wrap_node(node)
	rawset(node, "_cache", {})
	return setmetatable(node, Node)
end

local fn build_pills(result)
	if result == nil then
		return nil
	end
	if astral.Pill.is(result) then
		result = { result }
	end
	local built = {}
	for _, pill in ipairs(result) do
		if astral.Pill.is(pill) then
			built[#built + 1] = pill:build()
		elseif pill then
			built[#built + 1] = astral.Pill.new(pill.text, pill):build()
		end
	end
	return #built > 0 and built or nil
end

fn astral.ui.decorate(target, decorator, on_press)
	return Registration({ native.decorate(target, |node| -> build_pills(decorator(wrap_node(node))), on_press and fn(node, action)
		on_press(wrap_node(node), action)
	end) })
end

fn astral.ui.message_background(decorator)
	return Registration({ native.message_background(fn(node)
		local style = decorator(wrap_node(node))
		if type(style) != "table" or style.color == nil then
			return nil
		end
		return {
			color = astral.Color.from(style.color).value,
			radius = style.radius or 0,
			bubble = style.bubble == true,
			reply = style.reply,
			name = style.name,
			time = style.time,
			grouping = style.grouping,
			padding_x = style.padding_x,
			padding_y = style.padding_y,
			blur = style.blur,
			corner_curve = style.corner_curve,
			media_corners = style.media_corners,
			round_outer = style.round_outer == true,
			group_spacing = style.group_spacing,
			group_gap = style.group_gap,
			roomy = style.roomy == true,
			border_color = style.border_color != nil and astral.Color.from(style.border_color).value or nil,
			border_width = style.border_width,
		}
	end) })
end

fn astral.ui.message_action(label, callback, options)
	local wrapped = options
	if options?.when then
		wrapped = {
			icon = options.icon,
			danger = options.danger,
			keep_menu = options.keep_menu,
			place = options.place,
			after = options.after,
			when = fn(node)
				local shown = options.when(wrap_node(node))
				return type(shown) == "string" and shown or shown == true
			end,
		}
	end
	return Registration({ native.message_action(label, |node| -> callback(wrap_node(node)), wrapped) })
end

local fn message_menu(node)
	local menu = wrap_node(node)
	rawset(menu, "kind", "message")
	return menu
end

local fn lists_menu(menus, kind)
	if menus == nil then
		return kind != "message"
	end
	return menus:contains(kind)
end

local fn joins_message_menus(menus)
	return menus != nil and (menus:contains("message") or menus:contains("media"))
end

local fn joins_other_menus(menus)
	return menus == nil or menus:findindex(|kind| -> kind != "message" and kind != "media") != nil
end

fn astral.ui.menu_action(label, callback, options)
	local menus = options?.menus
	local fn shown(menu)
		local listed = lists_menu(menus, menu.kind) or menu.media != nil and lists_menu(menus, "media")
		if not listed then
			return false
		end
		if options?.when then
			return options.when(menu) == true
		end
		return true
	end
	local handles = {}
	if joins_other_menus(menus) then
		handles[1] = native.menu_action(label, |menu| -> callback(wrap_node(menu)), {
			icon = options?.icon,
			after = options?.after,
			danger = options?.danger,
			keep_menu = options?.keep_menu,
			when = (menus != nil or options?.when != nil) and |menu| -> shown(wrap_node(menu)) or nil,
		})
	end
	if joins_message_menus(menus) then
		handles[#handles + 1] = native.message_action(label, |node| -> callback(message_menu(node)), {
			icon = options?.icon,
			danger = options?.danger,
			keep_menu = options?.keep_menu,
			place = options?.place,
			when = |node| -> shown(message_menu(node)),
		})
	end
	return Registration(handles)
end

fn astral.ui.composer(formatter)
	return Registration({ native.composer(formatter) })
end

fn astral.ui.sheet(spec, handler)
	local id = native.sheet(spec, fn(action, value)
		if handler then
			handler(action, value)
		end
	end)
	return {
		id = id,
		update = fn(_, next_spec)
			native.sheet_update(id, next_spec)
		end,
		close = fn()
			native.sheet_close(id)
		end,
	}
end

astral.ui.sheet_update = nil
astral.ui.sheet_close = nil

local fn element(kind, fields, children)
	local item = { type = kind }
	for key, value in fields or {} do
		item[key] = value
	end
	if children then
		item.items = children
	end
	return item
end

local fn text_element(kind)
	return fn(text, fields)
		local item = element(kind, fields)
		item.text = text
		return item
	end
end

local fn container(kind)
	return fn(fields, children)
		if children == nil and fields[1] != nil then
			return element(kind, nil, fields)
		end
		return element(kind, fields, children or {})
	end
end

astral.ui.build = {
	heading = text_element("heading"),
	text = text_element("text"),
	code = text_element("code"),
	row = container("row"),
	column = container("column"),
	image = fn(url, fields)
		local item = element("image", fields)
		item.url = url
		return item
	end,
	icon = fn(name, fields)
		local item = element("icon", fields)
		item.name = name
		return item
	end,
	button = fn(label, action, fields)
		local entry = { label = label, action = action }
		for key, value in fields or {} do
			entry[key] = value
		end
		return { type = "buttons", buttons = { entry } }
	end,
	buttons = fn(entries, fields)
		local item = element("buttons", fields)
		item.buttons = entries
		return item
	end,
	input = fn(action, fields)
		local item = element("input", fields)
		item.action = action
		return item
	end,
	divider = || -> { type = "divider" },
	spacer = |size| -> { type = "spacer", size = size },
	web = fn(source, fields)
		local item = element("web", fields)
		if type(source) == "string" and source:sub(1, 8) == "https://" then
			item.url = source
		else
			item.html = source
		end
		return item
	end,
}

local fn flattened(items)
	local result = {}
	for _, item in ipairs(items or {}) do
		if type(item) == "table" and item.type == nil and item[1] != nil then
			for _position, nested in ipairs(flattened(item)) do
				result[#result + 1] = nested
			end
		elseif item then
			if type(item) == "table" and item.items then
				item.items = flattened(item.items)
			end
			result[#result + 1] = item
		end
	end
	return result
end

local reading = nil
local Signal = {}
Signal.__index = Signal

fn astral.signal(initial)
	return setmetatable({ value = initial, watchers = {} }, Signal)
end

fn Signal:get()
	if reading then
		reading[self] = true
	end
	return self.value
end

fn Signal:set(value)
	if type(value) != "table" and rawequal(self.value, value) then
		return
	end
	self.value = value
	local watchers = {}
	for watcher in pairs(self.watchers) do
		watchers[#watchers + 1] = watcher
	end
	for _, watcher in ipairs(watchers) do
		watcher(value)
	end
end

fn Signal:update(change)
	self:set(change(self.value))
end

fn Signal:subscribe(watcher)
	self.watchers[watcher] = true
	return fn()
		self.watchers[watcher] = nil
	end
end

local fn tracked(work)
	local previous = reading
	reading = {}
	local ok, result = pcall(work)
	local read = reading
	reading = previous
	if not ok then
		error(result, 0)
	end
	return result, read
end

fn astral.ui.mount(render, state, actions)
	local view = { state = state or {} }
	local sheet
	local watched = {}
	local closed = false
	local fn unwatch()
		for signal, watcher in pairs(watched) do
			signal.watchers[watcher] = nil
		end
		watched = {}
	end
	local fn spec()
		local described, read = tracked(|| -> render(view.state, view))
		unwatch()
		for signal in pairs(read) do
			local watcher = fn()
				view.update()
			end
			signal.watchers[watcher] = true
			watched[signal] = watcher
		end
		described.items = flattened(described.items)
		described.header = described.header and flattened(described.header)
		described.footer = described.footer and flattened(described.footer)
		return described
	end
	fn view.update(changes)
		for key, value in changes or {} do
			view.state[key] = value
		end
		if sheet and not closed then
			sheet:update(spec())
		end
	end
	fn view.close()
		if sheet then
			sheet:close()
		end
	end
	sheet = astral.ui.sheet(spec(), fn(action, value)
		if action == "closed" then
			closed = true
			unwatch()
		end
		local name, argument = tostring(action):match("^([^:]+):?(.*)$")
		local handler = actions and (actions[action] or actions[name])
		if handler then
			local changes = handler(view.state, value, argument != "" and argument or nil, view)
			if type(changes) == "table" then
				view.update(changes)
			else
				view.update()
			end
		end
	end)
	view.sheet = sheet
	return view
end

fn astral.ui.toast(title, message)
	return native.toast(title, message)
end

fn astral.ui.web_auth(url, callback_url, callback)
	return native.web_auth(url, callback_url, callback)
end

fn astral.ui.cancel_web_auth(request)
	return native.cancel_web_auth(request)
end

local fn oauth_encode(text)
	return (tostring(text):gsub("[^%w%-%._~]", |character| -> string.format("%%%02X", character:byte())))
end

local fn authorize_query(client_id, scopes, options)
	local query = { $"client_id={client_id}", "response_type=code", "scope=" .. oauth_encode(table.concat(scopes, " ")) }
	for _, key in ipairs({ "redirect_uri", "state", "prompt" }) do
		if type(options[key]) == "string" then
			query[#query + 1] = $"{key}={oauth_encode(options[key])}"
		end
	end
	return table.concat(query, "&")
end

fn astral.supports(path)
	assert(type(path) == "string" and path != "", "astral.supports: path must be a non-empty string")
	local qualified = path:match("^astral%.") and path or "astral." .. path
	local gated = native.platform_supports(qualified)
	if gated != nil then
		return gated
	end
	local value = astral
	for part in qualified:sub(#"astral." + 1):gmatch("[^.]+") do
		if type(value) != "table" then
			return false
		end
		local ok, found = pcall(|| -> value[part])
		if not ok then
			return false
		end
		value = found
	end
	return value != nil
end

fn astral.discord.authorize(client_id, scopes, callback, options)
	options = options or {}
	assert(type(client_id) == "string" and client_id:match("^%d+$"), "astral.discord.authorize: client_id must be a snowflake")
	assert(type(scopes) == "table" and #scopes > 0, "astral.discord.authorize: scopes must list at least one scope")
	assert(type(callback) == "function", "astral.discord.authorize: callback must be a function")
	return astral.discord.request({
		method = "POST",
		path = "/oauth2/authorize?" .. authorize_query(client_id, scopes, options),
		body = { authorize = true, permissions = "0", integration_type = 0 },
	}, fn(response)
		local ok, decoded = pcall(astral.json.decode, response.body or "")
		local location = ok and type(decoded) == "table" and decoded.location or nil
		local code = type(location) == "string" and location:match("[?&]code=([^&#]+)") or nil
		if code then
			callback(code, location)
		else
			callback(nil, nil, response.error or $"HTTP {response.status}")
		end
	end)
end

local fn text_style(style)
	return {
		kind = style.kind,
		when = style.when,
		color = style.color != nil and astral.Color.from(style.color).value or nil,
		image = style.image,
		round = style.round,
		hide_at = style.hide_at,
		after = style.after,
		still = style.still,
	}
end

fn astral.ui.style_text(styler)
	if type(styler) == "table" then
		return Registration({ native.style_text(text_style(styler)) })
	end
	return Registration({ native.style_text(fn(node)
		local style = styler(wrap_node(node))
		if style == nil then
			return nil
		end
		if type(style) != "table" or astral.Color.is(style) then
			style = { color = style }
		end
		return text_style(style)
	end) })
end

local fn shown_label(selector)
	local key = selector.string
	return native.shown_string(key) or selector.label or astral.i18n.discord(key) or key
end

local fn shown_ending(selector)
	return selector.string and native.shown_ending(selector.string) or tostring(selector.text_suffix)
end

local CONDITION_FIELDS = { type = "t", id = "i", label = "l", text = "x", source = "s" }

local RELATIVE_WAYS = { nearest = "N", around = "A", after = "F" }

local fn condition(wanted)
	local parts = {}
	for field, mark in CONDITION_FIELDS do
		local value = wanted[field]
		if value != nil then
			parts[#parts + 1] = mark .. tostring(value):gsub("%c", "")
		end
	end
	if wanted.string then
		parts[#parts + 1] = "x" .. shown_label({ string = wanted.string, label = wanted.text })
	end
	if #parts == 0 then
		error("a selector's nearest, around or after names nothing", 0)
	end
	return table.concat(parts, "\28")
end

local fn relative_path(selector)
	local wanted, way
	for field, mark in RELATIVE_WAYS do
		if selector[field] != nil then
			wanted, way = selector[field], mark
		end
	end
	if wanted == nil then
		return selector.path
	end
	local conditions = {}
	for index, one in ipairs(wanted[1] and wanted or { wanted }) do
		conditions[index] = condition(one)
	end
	return way .. table.concat(conditions, "\31") .. "\29" .. (selector.path or "")
end

local fn node_selector(selector)
	local id, kind = selector, nil
	if type(selector) == "table" then
		id, kind = selector.id, relative_path(selector) or selector.type
		if selector.text_suffix then
			id = $"text<:{shown_ending(selector):reverse()}"
		elseif selector.label or selector.string then
			local label = selector.string and shown_label(selector) or selector.label
			id = $"label:{tostring(label)}\31"
		elseif selector.source then
			id = $"source:{tostring(selector.source)}"
		end
		if selector.within then
			id = "within:" .. tostring(selector.within) .. "\29" .. tostring(id or "")
		end
	end
	return id, kind
end

fn astral.ui.hide(selector)
	local id, kind = node_selector(selector)
	return native.hide(id, kind)
end

fn astral.ui.on(selector, event, listener)
	local id, kind = node_selector(selector)
	return native.on(id, kind, fn(node, payload)
		return listener(wrap_node(node), payload)
	end, event)
end

fn astral.ui.show(selector)
	local id, kind = node_selector(selector)
	return native.show(id, kind)
end

local fn node_patch(result)
	local patch = {}
	for field, value in result do
		if field:find("color$") or field == "background" then
			patch[field] = astral.Color.from(value).value
		elseif field == "gradient" and type(value) == "table" then
			local gradient_colors = {}
			for index, color in ipairs(value.colors or {}) do
				gradient_colors[index] = astral.Color.from(color).value
			end
			patch.gradient = { angle = value.angle, colors = gradient_colors }
		elseif field == "props" and type(value) == "table" then
			local props = {}
			for name, item in value do
				props[name] = astral.Color.is(item) and item.value or item
			end
			patch.props = props
		else
			patch[field] = value
		end
	end
	return patch
end

fn astral.ui.patch(selector, patcher)
	local id, kind = node_selector(selector)
	if type(patcher) == "table" then
		return Registration({ native.patch(id, kind, node_patch(patcher)) })
	end
	return Registration({ native.patch(id, kind, fn(node)
		local result = patcher(node)
		return type(result) == "table" and node_patch(result) or result
	end) })
end

local MOST_WAITS = 8
local LOOK_AGAIN_MS = 50
local BUSY_MS = 10
local BEING_DRAWN_MS = 10
local WAIT_MS = 5000
local LONGEST_WAIT_MS = 60000
local waits = 0

local fn find_drawn(selector)
	local node, is_busy = native.drawn_node(node_selector(selector))
	return node and astral.ui.node(node), is_busy
end

local fn watch(group, wanted, look)
	if type(wanted) == "function" then
		group:every(LOOK_AGAIN_MS, || -> look())
		return
	end
	local is_asked = false
	local id, kind = node_selector(wanted)
	group:own(Registration({ native.patch(id, kind, fn()
		if not is_asked then
			is_asked = true
			group:after(0, fn()
				is_asked = false
				look()
			end)
		end
	end) }))
end

fn astral.ui.wait_for(wanted, options)
	local _, main = coroutine.running()
	if main then
		error("astral.ui.wait_for: call it inside astral.async", 2)
	elseif waits == MOST_WAITS then
		error($"astral.ui.wait_for: at most {MOST_WAITS} waits at once", 2)
	end
	local within = options?.within or WAIT_MS
	if type(within) != "number" or within < 0 or within > LONGEST_WAIT_MS then
		error($"astral.ui.wait_for: within is 0 to {LONGEST_WAIT_MS} milliseconds", 2)
	end
	local find = type(wanted) == "function" and (|| -> (wanted())) or || -> find_drawn(wanted)
	local group = astral.task.group()
	waits += 1
	defer
		waits -= 1
		group:cancel()
	end
	return astral.await(fn(done)
		local is_done = false
		local fn finish(found)
			is_done = true
			done(found)
		end
		local fn look(is_last)
			if is_done then
				return
			end
			local found, is_busy = find()
			if is_busy then
				group:after(BUSY_MS, || -> look(is_last))
			elseif found or is_last then
				finish(found or nil)
			end
		end
		if type(wanted) != "function" then
			watch(group, wanted, look)
		end
		look()
		if is_done then
			return
		elseif type(wanted) == "function" then
			watch(group, wanted, look)
		else
			group:after(BEING_DRAWN_MS, || -> look())
		end
		group:after(within, || -> look(true))
	end)
end

fn astral.ui.entrance(selector, options)
	options = options or {}
	local from = options.from or { opacity = 0, scale = 0.92 }
	local to = {}
	for property in from do
		to[property] = (property == "opacity" or property == "scale") and 1 or 0
	end
	local seen, count = {}, 0
	return astral.ui.patch(selector, fn(node)
		if node.node and not seen[node.node] then
			if count >= 4096 then
				seen, count = {}, 0
			end
			seen[node.node], count = true, count + 1
			astral.ui.animate(node.node, to, options.spring, from)
		end
	end)
end

local fn insert_spec(spec)
	if type(spec) != "table" then
		return spec
	end
	if (spec.touch or spec.watch) and not (spec.action and spec.label) then
		error("a node with touch or watch needs an action, and a label for people who use a screen reader", 0)
	end
	local converted = {}
	for field, value in spec do
		if (field == "color" and value == "text") or ((field == "background" or field == "radius") and value == "surface") then
			converted[field] = value
		elseif field == "color" or field == "background" then
			converted[field] = astral.Color.from(value).value
		elseif field == "runs" then
			local runs = {}
			for index, run in ipairs(value) do
				runs[index] = {
					text = run.text,
					color = run.color != nil and astral.Color.from(run.color).value or nil,
					bold = run.bold,
					italic = run.italic,
					underline = run.underline,
				}
			end
			converted[field] = runs
		elseif field == "children" or (type(field) == "number" and type(value) == "table") then
			local items = {}
			for index, child in ipairs(field == "children" and value or { value }) do
				items[index] = insert_spec(child)
			end
			converted[field] = field == "children" and items or items[1]
		else
			converted[field] = value
		end
	end
	if native.keep_origin then
		native.keep_origin(converted, spec)
	end
	return converted
end

local fn insert_one(selector, build, on_press)
	local id, kind, arrange = selector, nil, nil
	if type(selector) == "table" then
		id, kind, arrange = selector.id, relative_path(selector) or selector.type, selector.arrange
	end
	return native.insert(id, kind, |node| -> insert_spec(build(wrap_node(node))), on_press and fn(node, action, value)
		on_press(wrap_node(node), action, value)
	end, arrange)
end

local fn anchor_choices(selector)
	if type(selector) == "table" and selector[1] != nil then
		return selector
	end
end

local fn insert_pinned(choices, build, on_press)
	local pinned, handles = #choices + 1, {}
	for index, choice in ipairs(choices) do
		handles[index] = insert_one(choice, fn(node)
			if index > pinned then
				return nil
			end
			if index < pinned then
				pinned = index
				if index < #choices then
					astral.time.after(0, astral.ui.refresh)
				end
			end
			return build(node)
		end, on_press)
	end
	return Registration(handles)
end

fn astral.ui.insert(selector, build, on_press)
	local choices = anchor_choices(selector)
	if choices then
		return insert_pinned(choices, build, on_press)
	end
	return Registration({ insert_one(selector, build, on_press) })
end

fn astral.ui.region(anchor, tree, options)
	options = options or {}
	local on_press = options.on_press
	local id = native.region_mount(anchor, insert_spec(tree), options.position == astral.InsertPosition.Start, on_press and fn(_, action, value)
		on_press(action, value)
	end)
	return {
		update = fn(_, next_tree)
			native.region_update(id, insert_spec(next_tree))
		end,
		node = |_, key| -> native.region_node(id, key),
		remove = fn()
			native.region_remove(id)
		end,
	}
end

local COMPOSER_ICON_COLOR = 0xFFABACB2
local COMPOSER_PILL = "composer-pill"
local COMPOSER_PILL_FRAME = {
	row = true,
	fill = true,
	justify = astral.Justify.End,
	padding = { 16, 0, 16, 6 },
}
local COMPOSER_PILL_STYLE = {
	row = true,
	align = astral.Align.Center,
	background = "surface",
	radius = 12,
	padding = { 8, 2, 8, 2 },
}

local fn composer_button_node(key, options, size)
	return {
		type = astral.InsertNodeType.View,
		row = true,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		width = size,
		height = size,
		radius = size / 2,
		action = key,
		label = options.label,
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = options.icon,
				width = 20,
				height = 20,
				color = options.color or COMPOSER_ICON_COLOR,
			},
		},
	}
end

fn astral.ui.composer_button(key, options, on_press)
	native.register_composer_button(key, options.label or key, options.icon or "")
	local fn shown(node)
		return not options.visible or options.visible(node)
	end
	local fn pressed(node, action)
		if action == key then
			on_press(node)
		end
	end
	astral.ui.insert({ id = "composer.expressions", path = "^", arrange = key }, fn(node)
		if native.composer_in_pill(key) or not shown(node) then
			return nil
		end
		return composer_button_node(key, options, 32)
	end, pressed)
	astral.ui.insert({ id = "chat-input-container", arrange = key }, fn(node)
		if not native.composer_in_pill(key) or not shown(node) then
			return nil
		end
		local button = composer_button_node(key, options, 32)
		button.height = 28
		button.radius = 8
		button.children[1].color = options.color or "text"
		button.margin = { 2, 0, 2, 0 }
		button.group = COMPOSER_PILL
		button.group_style = COMPOSER_PILL_STYLE
		button.group_frame = COMPOSER_PILL_FRAME
		button.position = astral.InsertPosition.Start
		return button
	end, pressed)
end

fn astral.ui.relabel(target, relabeler)
	return Registration({ native.relabel(target, |node| -> relabeler(wrap_node(node))) })
end

local toast_show, toast_update, toast_close = astral.ui.toast_show, astral.ui.toast_update, astral.ui.toast_close
astral.ui.toast_show, astral.ui.toast_update, astral.ui.toast_close = nil, nil, nil
local native_toasts = toast_show != nil

local TOAST_FIELDS = { "title", "content", "icon", "duration", "tinted_icon", "position", "passthrough", "announce" }

local fn toast_spec(options)
	local spec = {}
	for _, key in ipairs(TOAST_FIELDS) do
		spec[key] = options[key]
	end
	if type(options.progress) == "number" then
		spec.progress = options.progress
	end
	if type(options.buttons) == "table" then
		spec.buttons = {}
		for index, button in ipairs(options.buttons) do
			spec.buttons[index] = { content = tostring(button.content or ""), variant = button.variant }
		end
	end
	return spec
end

local Toast = astral.class("Toast")

fn Toast:init(options)
	self.options = options
	self.id = toast_show(toast_spec(options), fn(action, value)
		if action == "closed" then
			self.closed = true
			if type(self.options.on_close) == "function" then
				self.options.on_close(self)
			end
			return
		end
		local button = self.options.buttons and self.options.buttons[tonumber(value)]
		if button and type(button.on_press) == "function" then
			button.on_press(self)
		end
	end)
end

fn Toast:update(changes)
	if self.closed then
		return
	end
	for key, value in changes do
		self.options[key] = value
	end
	toast_update(self.id, toast_spec(self.options))
end

fn Toast:close()
	if not self.closed then
		toast_close(self.id)
	end
end

fn Toast:describe()
	return tostring(self.options.title or self.id)
end

astral.toasts = {}

fn astral.toasts.show(options)
	if type(options) != "table" then
		error("astral.toasts.show: give a table of toast options", 2)
	end
	if (options.title or "") == "" and (options.content or "") == "" then
		error("astral.toasts.show: a toast needs a title or content", 2)
	end
	return Toast(options)
end

local TOAST_ICONS = {
	success = "res://ic_mana_circle_check",
	info = "res://ic_mana_circle_information",
	warning = "res://ic_mana_warning",
	error = "res://ic_mana_circle_x",
}

for kind, icon in TOAST_ICONS do
	astral.toasts[kind] = fn(title, options)
		local shown = {}
		for key, value in options or {} do
			shown[key] = value
		end
		shown.title = title
		shown.icon = shown.icon or icon
		return astral.toasts.show(shown)
	end
end

if native_toasts then
	fn astral.ui.toast(title, content)
		return astral.toasts.show({ title = title, content = content })
	end
end

local CHANNEL_MESSAGES = "^/api/v%d+/channels/(%d+)/messages$"
local MESSAGE_PLACES = {
	{ place = "chat", method = "GET", path = CHANNEL_MESSAGES },
	{ place = "pins", method = "GET", path = "^/api/v%d+/channels/%d+/[mesag/]*pins$" },
	{ place = "search", path = "^/api/v%d+/[%w@]+/[%w@/]*messages/search[tabs/]*$" },
}
local CREATE = { operation = "create", method = "POST", path = CHANNEL_MESSAGES }
local SENDS = {
	CREATE,
	{ operation = "edit", method = "PATCH", path = "^/api/v%d+/channels/(%d+)/messages/(%d+)$" },
	{ operation = "thread", method = "POST", path = "^/api/v%d+/channels/(%d+)/threads$" },
}
local REFUSED_STATUS = 400
local DEEPEST_LIST = 8
local UNSENT_ROW_DELAYS_MS = { 0, 150, 1500 }

local fn encode_message(value, original)
	local encode = native.encode_like or astral.json.encode
	return encode(value, original)
end

local OutgoingMessage = astral.class("OutgoingMessage")

fn OutgoingMessage:init(request, message, route, post)
	self.request = request
	self.post = post
	self.operation = route.operation
	self.preview = false
	self.channel_id, self.message_id = request.path:match(route.path)
	self.nonce = message.nonce != nil and tostring(message.nonce) or nil
	self.content = message.content or ""
end

fn OutgoingMessage:release(message)
	self:settle(message and self:changed(message) or {})
end

fn OutgoingMessage:cancel()
	if not self.answer then
		self:settle(self:unsent())
	end
end

fn OutgoingMessage:settle(answer)
	if self.answer then
		return
	end
	self.answer = answer
	if not self.held then
		return
	end
	if answer.status then
		astral.net.respond(self.request.id, answer)
	else
		astral.net.release(self.request.id, answer)
	end
end

fn OutgoingMessage:hold()
	self.held = self.answer == nil
	return self.held and astral.net.HOLD or self.answer
end

fn OutgoingMessage:changed(message)
	if self.post then
		self.post.message = message
	end
	return { body = encode_message(self.post or message, self.request.body) }
end

fn OutgoingMessage:author()
	local me = astral.discord.me()
	local known, user = pcall(astral.discord.user, me)
	return known and user or { id = me, username = "" }
end

fn OutgoingMessage:remove_row()
	if not self.nonce then
		return
	end
	for _, delay in ipairs(UNSENT_ROW_DELAYS_MS) do
		astral.time.after(delay, || -> astral.messages.delete_local(self.channel_id, self.nonce))
	end
end

local fn json_answer(status, body)
	return { status = status, headers = { ["content-type"] = "application/json" }, body = astral.json.encode(body) }
end

fn OutgoingMessage:unchanged()
	local allowed, message = pcall(astral.discord.raw_message, self.channel_id, self.message_id)
	return allowed and message and json_answer(200, message) or nil
end

fn OutgoingMessage:unsent()
	if self.operation != CREATE.operation then
		local unchanged = self.message_id and self:unchanged()
		return unchanged or json_answer(REFUSED_STATUS, { code = 0, message = native.refusal_text() })
	end
	self:remove_row()
	local message = {
		id = self.nonce or "0",
		nonce = self.nonce,
		channel_id = self.channel_id,
		content = self.content,
		type = 0,
		flags = 0,
		author = self:author(),
		timestamp = astral.time.iso(astral.time.now_ms()),
	}
	for _, list in ipairs({ "attachments", "embeds", "mentions", "mention_roles" }) do
		message[list] = astral.json.array()
	end
	return json_answer(200, message)
end

local fn sent_message(body, route)
	if type(body) != "table" then
		return nil
	end
	if route.operation == "thread" then
		return type(body.message) == "table" and body.message or nil, body
	end
	if route.operation == "edit" and type(body.content) != "string" then
		return nil
	end
	return body
end

local fn send_hook(ask, route)
	return fn(request)
		local message, post = sent_message(astral.json.decode(request.body or ""), route)
		if not message then
			return nil
		end
		local outgoing = OutgoingMessage(request, message, route, post)
		local answer = ask(message, outgoing)
		if answer == astral.net.HOLD then
			return outgoing:hold()
		end
		if outgoing.answer then
			return outgoing.answer
		end
		if answer == false then
			return outgoing:unsent()
		end
		return type(answer) == "table" and outgoing:changed(answer) or nil
	end
end

local fn preview_hook(ask)
	local fn ignore() end
	return fn(content, channel_id)
		local context = {
			channel_id = channel_id,
			operation = CREATE.operation,
			preview = true,
			content = content,
			release = ignore,
			cancel = ignore,
		}
		local answer = answer_now(ask, { content = content }, context)
		if answer == false then
			return false
		end
		return type(answer) == "table" and type(answer.content) == "string" and answer.content or nil
	end
end

local fn gateway_hook(ask)
	return fn(event)
		local message = event.data
		if type(message) != "table" then
			return nil
		end
		local edited = event.type == astral.DispatchType.MessageUpdate
		local answer = ask(message, { channel_id = message.channel_id, edited = edited, history = false, place = "chat" })
		if answer == false or type(answer) == "table" then
			return answer
		end
		return nil
	end
end

local is_message = |value| -> value.id != nil and type(value.content) == "string"
local read_node

local fn read_item(item, ask, depth)
	if type(item) != "table" then
		return item, false
	end
	if is_message(item) then
		local answer = ask(item)
		if answer == false or type(answer) == "table" then
			return answer, true
		end
		return item, false
	end
	if type(item.message) == "table" and is_message(item.message) then
		local message, changed = read_item(item.message, ask, depth)
		if message == false then
			return false, true
		end
		item.message = message
		return item, changed
	end
	if depth == 0 or #item == 0 then
		return item, false
	end
	local changed = read_node(item, ask, depth - 1)
	if #item == 0 then
		return false, true
	end
	return item, changed
end

read_node = fn(node, ask, depth)
	local changed = false
	local count, kept = #node, 0
	for index = 1, count do
		local item, item_changed = read_item(node[index], ask, depth)
		if item != false then
			kept += 1
			node[kept] = item
		end
		changed = changed or item_changed
	end
	for index = count, kept + 1, -1 do
		node[index] = nil
	end
	if count > 0 or depth == 0 then
		return changed
	end
	for _, value in pairs(node) do
		if type(value) == "table" then
			changed = read_node(value, ask, depth - 1) or changed
		end
	end
	return changed
end

local fn history_hook(ask, place)
	return fn(request, response)
		local shared = response.status == 200 and native.answer_json and native.answer_json()
		local answer = shared or (response.status == 200 and astral.json.decode(response.body))
		if type(answer) != "table" then
			return nil
		end
		local open = request.path:match("/channels/(%d+)/")
		local changed = read_node(answer, |message| -> ask(message, {
			channel_id = message.channel_id or open,
			edited = false,
			history = true,
			place = place,
		}), DEEPEST_LIST)
		if shared then
			rawset(response, "json", changed and shared or nil)
			return nil
		end
		return changed and { body = encode_message(answer, response.body) } or nil
	end
end

astral.messages = astral.messages or {}

fn astral.messages.hook(hooks)
	if type(hooks) != "table" or (type(hooks.send) != "function" and type(hooks.receive) != "function") then
		error("astral.messages.hook: give a send or receive function", 2)
	end
	if hooks.send then
		local every = native.hooks_every_send()
		for _, route in ipairs(every and SENDS or { CREATE }) do
			astral.net.intercept({
				method = route.method,
				path = route.path,
				required = hooks.required,
				request = send_hook(hooks.send, route),
			})
		end
		if every then
			native.preview_send(preview_hook(hooks.send))
		end
	end
	if hooks.receive then
		astral.events.on(astral.Event.Gateway, gateway_hook(hooks.receive), { astral.DispatchType.MessageCreate, astral.DispatchType.MessageUpdate })
		for _, shown in ipairs(MESSAGE_PLACES) do
			astral.net.intercept({ method = shown.method, path = shown.path, response = history_hook(hooks.receive, shown.place) })
		end
	end
end

local MessageLayer = astral.class("MessageLayer")

fn MessageLayer:init(id)
	self.id = id
end

fn MessageLayer:redraw(messages)
	native.redraw_layers(messages)
end

fn MessageLayer:remove()
	native.remove_layer(self.id)
end

fn astral.messages.layer(draw)
	local layer = MessageLayer(native.add_layer(draw))
	astral.time.after(0, || -> layer:redraw())
	return layer
end

local LiveRows = astral.class("LiveRows")

fn LiveRows:init(id)
	self.id = id
end

fn LiveRows:all()
	return native.live_rows(self.id)
end

fn LiveRows:get(id)
	return native.live_rows(self.id, tostring(id))
end

fn LiveRows:count()
	return native.live_count(self.id)
end

fn LiveRows:remove()
	native.live_remove(self.id)
end

fn astral.live(options)
	return LiveRows(native.live_follow(options))
end
