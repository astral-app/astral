use super::Lua;
use crate::api::HostFunction;
use crate::host::Plugin;

impl Lua {
    /// Pushes `body` as a closure whose one upvalue is `plugin`, the shape every host function
    /// has. `plugin` is only stored here; the host functions that read it back rely on it staying
    /// alive for as long as the closure can run.
    pub fn push_host_function(&mut self, plugin: *mut Plugin, body: HostFunction) {
        self.push_address(plugin);
        self.push_closure(body, 1);
    }

    /// Pushes `plugin` as light userdata, the first upvalue a host closure reads it back from.
    pub fn push_plugin_pointer(&mut self, plugin: *mut Plugin) {
        self.push_address(plugin);
    }

    /// Pushes the `astral.enums` table.
    pub fn push_enums(&mut self) {
        crate::enums::push_all(self);
    }
}
