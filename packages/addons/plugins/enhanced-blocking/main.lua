local t = astral.i18n.t

local settings = astral.settings.section(t("PLUGIN_NAME"))

settings:entities("users", t("HIDDEN_USERS"), "users", t("HIDDEN_USERS_SUBTITLE"))
settings:text("keywords", t("HIDDEN_KEYWORDS"), "", { max_length = 8192, subtitle = t("HIDDEN_KEYWORDS_SUBTITLE") })
settings:switch("replies", t("HIDE_REPLIES"), true, t("HIDE_REPLIES_SUBTITLE"))
settings:switch("blocked", t("HIDE_BLOCKED"), true, t("HIDE_BLOCKED_SUBTITLE"))

local unhoisted = astral.settings.section(t("UNHOISTED"))
unhoisted:switch("unhoistedMessages", t("UNHOISTED_MESSAGES"), false, t("UNHOISTED_MESSAGES_SUBTITLE"))
unhoisted:switch("unhoistedMembers", t("UNHOISTED_MEMBERS"), false, t("UNHOISTED_MEMBERS_SUBTITLE"))

local MEMBER_ROW = "channel.details.member:"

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
		keywords = {}
		for index, keyword in ipairs(lines(words, 64, 128)) do
			keywords[index] = astral.i18n.fold(keyword)
		end
	end
end

local fn hidden_user(id)
	if type(id) != "string" then
		return false
	end
	return hidden_users[id] == true or (astral.settings.values.blocked and astral.discord.relationship(id) == "blocked")
end

local fn has_hoisted_role(guild)
	for _, role in pairs(guild.roles) do
		if role.hoist then
			return true
		end
	end
	return false
end

local fn is_unhoisted(guild_id, user_id, known_roles)
	if not guild_id or not user_id or user_id == astral.discord.me() then
		return false
	end
	local guild = astral.discord.guild(guild_id)
	local roles = known_roles or astral.discord.member(guild_id, user_id)?.roles
	if not guild or not roles or astral.discord.user(user_id)?.bot then
		return false
	end
	for _, id in ipairs(roles) do
		if guild.roles[id]?.hoist then
			return false
		end
	end
	return has_hoisted_role(guild)
end

local fn hides_unhoisted(channel_id, user_id, known_roles)
	return astral.settings.values.unhoistedMessages == true
		and is_unhoisted(channel_id and astral.discord.channel_guild(channel_id), user_id, known_roles)
end

local fn hides_content(content)
	local normalized = astral.i18n.fold(content)
	for _, keyword in ipairs(keywords) do
		if normalized:find(keyword, 1, true) then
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
	if not message?.author?.bot and hides_unhoisted(node.channel_id, author) then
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

astral.ui.patch({ id = MEMBER_ROW }, fn(node)
	local guild_id = node.channel_id and astral.discord.channel_guild(node.channel_id)
	return astral.settings.values.unhoistedMembers and is_unhoisted(guild_id, node.key) and { hidden = true } or nil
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

astral.messages.hook({
	receive = fn(message, context)
		local author = type(message.author) == "table" and message.author or {}
		if not author.bot and not message.webhook_id and hides_unhoisted(message.channel_id, author.id, message.member?.roles) then
			return false
		end
		if not context.history then
			return nil
		end
		refresh_rules()
		if hides_fetched(message) then
			return false
		end
		return nil
	end,
})

astral.events.on(astral.Event.Gateway, fn(event)
	local user = event.data?.user?.id
	if user and (astral.settings.values.unhoistedMessages or astral.settings.values.unhoistedMembers) then
		astral.time.after(0, || -> astral.ui.refresh({ user = user }))
	end
	return nil
end, { astral.DispatchType.GuildMemberUpdate })

astral.events.on(astral.Event.Gateway, fn()
	astral.time.after(0, astral.ui.refresh)
	return nil
end, { astral.DispatchType.Ready, astral.DispatchType.RelationshipAdd, astral.DispatchType.RelationshipUpdate, astral.DispatchType.RelationshipRemove })
