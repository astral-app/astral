astral.discord.accounts(fn(accounts)
	astral.log($"signed in as {accounts[1]?.username ?? 'nobody'}")
end)

astral.settings.button("sign-in", "Sign in with Discord", fn()
	astral.discord.authorize("123456789012345678", { "identify" }, fn(code)
		astral.log(code and "signed in" or "not signed in")
	end)
end)

local friends = astral.live({
	from = astral.LiveSource.Relationships,
	where = |row| -> row.type == astral.Relationship.Friend,
	remember = "friends",
	on_change = fn(change)
		for _, friend in ipairs(change.removed) do
			astral.toasts.info(friend.user.username .. (change.away and " left while you were away" or " left"))
		end
	end,
})
astral.log(friends:count(), "friends")
