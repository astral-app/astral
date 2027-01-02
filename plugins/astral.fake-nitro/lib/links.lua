local EMOJI_CDN = "https://cdn.discordapp.com/emojis/"
local STICKER_CDN = "https://media.discordapp.net/stickers/"
local FORMAT_APNG, FORMAT_LOTTIE, FORMAT_GIF = 2, 3, 4
local HOSTS = { ["cdn.discordapp.com"] = true, ["media.discordapp.net"] = true }
local MEDIA_EMBEDS = { image = true, gifv = true }

local links = { LOTTIE = FORMAT_LOTTIE }

local fn encode(text)
	return (text:gsub(
		"[^%w%-_%.!~%*'%(%)]",
			|character| -> string.format("%%%02X", character:byte())
	))
end

local fn decode(text)
	local decoded = text:gsub("%+", " "):gsub("%%(%x%x)", |hex| -> string.char(tonumber(hex, 16)))
	return utf8.len(decoded) and decoded or text
end

local fn query_value(query, key)
	for name, value in query:gmatch("([^&=]+)=([^&]*)") do
		if name == key then
			return decode(value)
		end
	end
	return nil
end

local fn named(link, query)
	local name = query_value(query, "name")
	link.name = name != "" and name or nil
	return link
end

fn links.parse(url)
	local base, query = url:match("^([^%?#]+)%??([^#]*)$")
	local host, path = (base or ""):match("^https://([^/]+)/(.+)$")
	if not host or not HOSTS[host:lower()] then
		return nil
	end
	local folder, id, extension = path:match("^(%a+)/(%d+)%.(%w+)$")
	folder = folder and folder:lower()
	if folder == "emojis" or folder == "stickers" then
		local animated = extension:lower() == "gif" or query_value(query, "animated") == "true"
		return named(
			{ kind = folder == "emojis" and "emoji" or "sticker", id = id, animated = animated },
			query
		)
	end
	local uploaded = host:lower() == "media.discordapp.net"
		and path:match("^attachments/%d+/%d+/(%d+)%.[gG][iI][fF]$")
	return uploaded and named({ kind = "sticker", id = uploaded, animated = true }, query) or nil
end

local fn touches(character)
	return character != "" and not character:match("%s")
end

fn links.replace_emojis(content, options)
	local pieces, converted = {}, {}
	local position, last_link_end = 1, nil
	while true do
		local start, finish, animated, name, id = content:find("<(a?):([%w_]+):(%d+)>", position)
		if not start then
			break
		end
		pieces[#pieces + 1] = content:sub(position, start - 1)
		if options.usable(id) then
			pieces[#pieces + 1] = content:sub(start, finish)
		else
			converted[#converted + 1] = id
			local flag = animated == "a" and "&animated=true" or ""
			local target = $"{EMOJI_CDN}{id}.webp?size={options.size}&name={encode(name)}{flag}"
			if options.hyperlink then
				pieces[#pieces + 1] = $"[{name}]({target})"
			else
				local before = start != last_link_end
					and touches(content:sub(start - 1, start - 1))
					and " "
					or ""
				local after = touches(content:sub(finish + 1, finish + 1)) and " " or ""
				pieces[#pieces + 1] = before .. target .. after
				last_link_end = finish + 1
			end
		end
		position = finish + 1
	end
	pieces[#pieces + 1] = content:sub(position)
	return table.concat(pieces), converted
end

local fn native(sticker, guild)
	if not sticker or sticker.pack_id then
		return true
	end
	return sticker.available != false and sticker.guild_id != nil and sticker.guild_id == guild
end

fn links.plan_stickers(stickers, options)
	local all_native = true
	for _, entry in ipairs(stickers) do
		all_native = all_native and native(entry.sticker, options.guild)
	end
	if all_native then
		return { kind = "native" }
	end
	local written = {}
	for index, entry in ipairs(stickers) do
		local format = entry.sticker?.format_type
		if format == FORMAT_LOTTIE then
			return { kind = "unsupported" }
		end
		local name = entry.sticker?.name ?? "Sticker"
		local extension = format == FORMAT_GIF and "gif" or "png"
		local url = $"{STICKER_CDN}{entry.id}.{extension}?size={options.size}&name={encode(name)}"
		written[index] = options.hyperlink and $"[{name}]({url})" or url
	end
	return { kind = "links", content = table.concat(written, " ") }
end

local fn outside_code(content, change)
	local pieces, position = {}, 1
	while true do
		local open, open_end, ticks = content:find("(`+)", position)
		if not open then
			break
		end
		local search, close, close_end = open_end + 1, nil, nil
		while true do
			local start, finish, run = content:find("(`+)", search)
			if not start or run == ticks then
				close, close_end = start, finish
				break
			end
			search = finish + 1
		end
		if close then
			pieces[#pieces + 1] = change(content:sub(position, open - 1))
			pieces[#pieces + 1] = content:sub(open, close_end)
			position = close_end + 1
		else
			pieces[#pieces + 1] = change(content:sub(position, open_end))
			position = open_end + 1
		end
	end
	pieces[#pieces + 1] = change(content:sub(position))
	return table.concat(pieces)
end

fn links.replace_links(content, replace)
	return outside_code(content, fn(text)
		text = text:gsub("%[[^%]\n]*%]%(<?(https://[^%s%)>]+)>?%)", fn(url)
			local link = links.parse(url)
			return link and replace(link)
		end)
		return (text:gsub("<?https://[^%s<>%)%]]+>?", fn(match)
			local link = links.parse((match:gsub("^<", ""):gsub(">$", "")))
			return link and replace(link)
		end))
	end)
end

local fn markup(link, stored)
	local name = (stored?.name ?? link.name ?? "emoji"):gsub("[^%w_]", "_")
	name = #name < 2 and "emoji" or name:sub(1, 32)
	return string.format(
		"<%s:%s:%s>",
		(link.animated or stored?.animated) and "a" or "",
		name,
		link.id
	)
end

local fn sticker_item(link, stored)
	return {
		id = link.id,
		name = stored?.name ?? link.name ?? "Sticker",
		format_type = stored?.format_type ?? (link.animated and FORMAT_GIF or FORMAT_APNG),
	}
end

local fn without(embeds, dropped)
	local kept = astral.json.array()
	for _, embed in ipairs(embeds) do
		local link = MEDIA_EMBEDS[embed.type]
			and type(embed.url) == "string"
			and links.parse(embed.url)
		if not link or not dropped(link) then
			kept[#kept + 1] = embed
		end
	end
	return kept
end

fn links.show(message, options)
	local original = type(message.content) == "string" and message.content or ""
	local embeds = type(message.embeds) == "table" and message.embeds or {}
	local emojis, stickers, order = {}, {}, {}

	local fn add_sticker(link)
		if not stickers[link.id] then
			stickers[link.id] = true
			order[#order + 1] = link
		end
	end

	local content = links.replace_links(original, fn(link)
		if link.kind == "sticker" and options.stickers then
			add_sticker(link)
			return ""
		elseif link.kind == "emoji" and options.emojis then
			emojis[link.id] = true
			options.on_emoji(link.id)
			return markup(link, options.emoji(link.id))
		end
		return nil
	end)

	local kept = without(embeds, fn(link)
		if link.kind == "sticker" and options.stickers then
			add_sticker(link)
			return true
		end
		return link.kind == "emoji" and emojis[link.id] == true
	end)

	if content == original and #kept == #embeds then
		return false
	end
	if #order > 0 then
		content = content:match("^%s*(.-)%s*$")
		local items = astral.json.array()
		for _, item in ipairs(
			type(message.sticker_items) == "table" and message.sticker_items or {}
		) do
			items[#items + 1] = item
		end
		for _, link in ipairs(order) do
			options.on_sticker(link.id)
			items[#items + 1] = sticker_item(link, options.sticker(link.id))
		end
		message.sticker_items = items
	end
	message.content = content
	message.embeds = kept
	return true
end

return links
