astral.ui.decorate(astral.Target.MessageAuthor, fn(node)
	if not node.channel_id or not node.message_id then
		return nil
	end
	local message = astral.discord.message(node.channel_id, node.message_id)
	return { suffix = `{#message.content}` }
end)
