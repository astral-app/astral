local t = astral.i18n.t

local settings = astral.settings.section(t("PLUGIN_NAME"))

settings:entities("users", t("HIDDEN_USERS"), "users", t("HIDDEN_USERS_SUBTITLE"))
settings:text("keywords", t("HIDDEN_KEYWORDS"), "", { max_length = 8192, subtitle = t("HIDDEN_KEYWORDS_SUBTITLE") })
settings:switch("replies", t("HIDE_REPLIES"), true, t("HIDE_REPLIES_SUBTITLE"))
settings:switch("blocked", t("HIDE_BLOCKED"), true, t("HIDE_BLOCKED_SUBTITLE"))

local cached_users
local cached_keywords
local hidden_users = {}
local keywords = {}

local fn lines(value, maximum_count, maximum_length)
	local result = {}
	for raw in ($"{value}\n"):gmatch("(.-)\n") do
		local line = raw:gsub("\r", ""):match("^%s*(.-)%s*$")
		if line != "" and #line <= maximum_length then
			result[#result + 1] = line
			if #result >= maximum_count then
				break
			end
		end
	end
	return result
end

local fn refresh_rules()
	local users = astral.settings.values.users or ""
	local words = astral.settings.values.keywords or ""
	if users != cached_users then
		cached_users = users
		hidden_users = {}
		for _, id in ipairs(lines(users, 400, 20)) do
			if #id >= 15 and #id <= 20 and id:match("^%d+$") then
				hidden_users[id] = true
			end
		end
	end
	if words != cached_keywords then
		cached_keywords = words
		keywords = lines(words, 64, 128)
	end
end

local fn hidden_user(id)
	if type(id) != "string" then
		return false
	end
	return hidden_users[id] == true or (astral.settings.values.blocked and astral.discord.relationship(id) == "blocked")
end

local fn hides_content(content)
	local normalized = content:lower()
	for _, keyword in ipairs(keywords) do
		if normalized:find(keyword:lower(), 1, true) then
			return true
		end
	end
	return false
end

local fn referenced_author(message)
	local reference = message?.reference
	if type(reference) != "table" or not reference.channel_id or not reference.message_id then
		return nil
	end
	local referenced = astral.discord.message(reference.channel_id, reference.message_id)
	return referenced?.author and referenced.author.id
end

local fn hides_loaded(node)
	if not node.message_id or not node.channel_id then
		return false
	end
	refresh_rules()
	local message = astral.discord.message(node.channel_id, node.message_id)
	local author = node.author_id or (message?.author and message.author.id)
	if hidden_user(author) or (message?.content and hides_content(message.content)) then
		return true
	end
	return astral.settings.values.replies and hidden_user(referenced_author(message)) or false
end

astral.ui.patch("message-row", fn(node)
	if hides_loaded(node) then
		return { hidden = true }
	end
	return nil
end)

astral.events.on(astral.Event.MessageFilter, fn(message)
	if not message or message.from_me then
		return false
	end
	refresh_rules()
	if hidden_user(message.author_id) or hides_content(message.content or "") then
		return true
	end
	return astral.settings.values.replies and hidden_user(message.referenced_author_id) or false
end)

local fn hides_fetched(message)
	if type(message) != "table" or type(message.author) != "table" then
		return false
	end
	if hidden_user(message.author.id) or (type(message.content) == "string" and hides_content(message.content)) then
		return true
	end
	local referenced = type(message.referenced_message) == "table" and message.referenced_message.author
	return astral.settings.values.replies and type(referenced) == "table" and hidden_user(referenced.id) or false
end

astral.net.intercept({
	method = "GET",
	path = "^/api/v%d+/channels/%d+/messages$",
	response = fn(_request, response)
		if response.status != 200 then
			return nil
		end
		local messages = astral.json.decode(response.body)
		if type(messages) != "table" then
			return nil
		end
		refresh_rules()
		local visible = astral.json.array()
		for _, message in ipairs(messages) do
			if not hides_fetched(message) then
				visible[#visible + 1] = message
			end
		end
		if #visible == #messages then
			return nil
		end
		return { body = astral.json.encode(visible) }
	end,
})

astral.events.on(astral.Event.Gateway, fn()
	astral.time.after(0, astral.ui.refresh)
	return nil
end, { astral.DispatchType.Ready, astral.DispatchType.RelationshipAdd, astral.DispatchType.RelationshipUpdate, astral.DispatchType.RelationshipRemove })
