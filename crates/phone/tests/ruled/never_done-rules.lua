phone.soon("it stops being busy", || -> phone.eval("return tostring(astral.state.busy)") == "false", 1)
