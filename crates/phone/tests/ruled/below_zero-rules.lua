phone.always("never fewer than no unread messages", || -> tonumber(phone.eval("return astral.state.unread")) >= 0)
