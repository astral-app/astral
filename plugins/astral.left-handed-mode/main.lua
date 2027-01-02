local INPUT = { id = "composer" }

astral.ui.patch({ id = "composer.attachments", around = INPUT }, { reverse = true })
astral.ui.patch({ id = "composer.attachments", around = INPUT, path = "^" }, { reverse = true })
