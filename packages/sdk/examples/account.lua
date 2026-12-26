astral.discord.accounts(fn(accounts)
	astral.log($"signed in as {accounts[1]?.username ?? 'nobody'}")
end)

astral.settings.button("sign-in", "Sign in with Discord", fn()
	astral.discord.authorize("123456789012345678", { "identify" }, fn(code)
		astral.log(code and "signed in" or "not signed in")
	end)
end)
