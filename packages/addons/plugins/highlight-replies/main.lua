astral.ui.style_text({
	kind = astral.TextKind.Message,
	when = { { fact = astral.Fact.ReplyToMe, is = true } },
	color = astral.Color.Blurple:with_alpha(96),
})
