use astral_core::app;
use astral_core::discord::cache;
use astral_core::lua::host::voice;

use super::{
    AskedMenu, BTreeMap, BTreeSet, BotForm, Connection, Controls, EventDraft, Form, Forwarding,
    Gathering, Listening, ObjectEdit, Picking, Polling, Question, Reading, Search, Simulator, Slid,
    Stop, Subject, Value, Viewing, Waiting, World,
};

macro_rules! moment {
    ($($field:ident: $kind:ty),* $(,)?) => {
        /// Everything an addon or a tap can change about the simulated Discord, at one moment.
        pub struct Moment {
            $($field: $kind,)*
            voice: voice::Moment,
        }

        impl Simulator {
            /// Remembers how Discord is now. Only the newest moment can be put back.
            pub fn save_moment(&mut self) -> Moment {
                self.store.mark();

                Moment {
                    $($field: self.$field.clone(),)*
                    voice: voice::moment(),
                }
            }

            fn copy_from(&mut self, moment: &Moment) {
                $(self.$field.clone_from(&moment.$field);)*
            }
        }
    };
}

moment! {
    server: World,
    client: World,
    edits: Vec<ObjectEdit>,
    stack: Vec<Stop>,
    channel: String,
    draft: String,
    form: Form,
    renaming: Option<String>,
    friend_query: Option<String>,
    person: Option<String>,
    search: Search,
    slid: BTreeMap<i64, Slid>,
    controls: Controls,
    replying: Option<String>,
    quiet_reply: bool,
    editing: Option<String>,
    theme: String,
    held_channel: Option<String>,
    favorites: Vec<String>,
    unfollowed: BTreeSet<String>,
    browse_query: String,
    status_text: String,
    status_draft: Option<String>,
    own_name: Option<String>,
    name_draft: Option<String>,
    role_color: Option<u32>,
    server_muted: bool,
    voice_mode: Option<String>,
    asking: Option<&'static Question>,
    reordering: Option<astral_mirror::Choice>,
    under_sheet: Option<Value>,
    answers: BTreeMap<&'static str, String>,
    clear_after: usize,
    event: Option<EventDraft>,
    listed_asked: Option<String>,
    picking: Picking,
    reacting: bool,
    reaction: usize,
    reactors: Vec<String>,
    reaction_names: Vec<String>,
    details_tab: usize,
    forwarding: Forwarding,
    gathering: Gathering,
    tags: Vec<String>,
    invited: Vec<String>,
    invite_query: String,
    saved: Vec<(String, String)>,
    request: Form,
    managing: Subject,
    pressed: Option<String>,
    collapsed: BTreeSet<String>,
    revealed: BTreeSet<String>,
    polling: Polling,
    listening: Option<Listening>,
    viewing: Option<Viewing>,
    reading: Reading,
    waiting: Vec<Waiting>,
    bot_menu: Option<AskedMenu>,
    bot_form: Option<BotForm>,
    connection: Connection,
}

impl Simulator {
    /// Closes the pages astral and its addons opened.
    pub fn close_pages(&mut self) {
        while app::page_open() && app::back() {}
    }

    /// Puts Discord back to `moment`, and draws it when the screen shows something else.
    pub fn put_back(&mut self, moment: &Moment, strayed: bool) {
        let is_other = strayed || self.client.revision() != moment.client.revision();

        self.copy_from(moment);
        self.stop_loading();
        self.server.now_ms = self.now_ms as i64;
        self.client.now_ms = self.now_ms as i64;
        voice::put_back(&moment.voice);

        if self.store.put_back() {
            cache::forget_read();
        }

        if is_other {
            self.draw();
            self.keep_frame();
        }
    }
    /// Draws the messages on screen again while Discord's store has none of them.
    pub fn lose_stored_messages(&mut self) {
        self.store.lose_messages();
        cache::forget_read();
        app::refresh_decorations();
    }
}
