local fn avatar_url(id, guild_id)
	local user = astral.discord.user(id)
	return astral.discord.avatar_url({ id = id, avatar = user and user.avatar }, { size = 48, guild = guild_id })
end

astral.ui.style_text(fn(node)
	if node.kind != astral.TextKind.Typing or not node.user_id then
		return nil
	end
	return { image = avatar_url(node.user_id, node.guild_id), round = true }
end)
