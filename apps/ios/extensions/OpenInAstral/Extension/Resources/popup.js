(() => {
  // messages.ts
  async function ask(request) {
    return await browser.runtime.sendMessage({ logic: request });
  }
  var defaultSettings = {
    showBanner: true,
    instantOpen: false,
    urlScheme: "astral",
    enableInvites: true,
    enableUsers: true,
    enableChannels: true,
    enableFavorites: true
  };

  // popup.ts
  function checkbox(id) {
    const element = document.getElementById(id);
    return element instanceof HTMLInputElement ? element : undefined;
  }
  async function change(input) {
    const value = input.type === "checkbox" ? input.checked : input.value;
    if (typeof value !== "boolean") {
      await browser.storage.local.set({ [input.id]: value });
      return;
    }
    const updates = await ask({
      op: "popup_change",
      id: input.id,
      value,
      show_banner: checkbox("showBanner")?.checked ?? true,
      instant_open: checkbox("instantOpen")?.checked ?? false
    });
    for (const [id, checked] of Object.entries(updates)) {
      const target = checkbox(id);
      if (target)
        target.checked = checked;
    }
    await browser.storage.local.set(updates);
  }
  document.addEventListener("DOMContentLoaded", async () => {
    const settings = { ...defaultSettings, ...await browser.storage.local.get(defaultSettings) };
    for (const [key, value] of Object.entries(settings)) {
      const element = checkbox(key);
      if (!element)
        continue;
      if (element.type === "checkbox")
        element.checked = Boolean(value);
      else
        element.value = String(value);
    }
    document.querySelectorAll("input").forEach((input) => input.addEventListener("change", () => void change(input)));
  });
})();
