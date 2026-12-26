use astral_phone::page_loop::{Drawing, PageLoop, Painter, Way, is_kept};
use astral_world::Dice;

const STEPS: usize = 4000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drawn {
    page: u64,
    number: usize,
}

impl Drawing for Drawn {
    fn page(&self) -> u64 {
        self.page
    }
}

/// The rules as the page's script had them.
#[derive(Default)]
struct Script {
    kept: Vec<Drawn>,
    unread: Vec<Drawn>,
    drawing: bool,
}

fn collapsed(into: &mut Vec<Drawn>, frames: &[Drawn]) {
    for frame in frames {
        if into.last().is_some_and(|last| last.page == frame.page) {
            into.pop();
        }

        into.push(*frame);
    }
}

impl Script {
    fn show(&mut self, painter: Painter, fits: bool) -> Option<(Way, Vec<Drawn>)> {
        if self.kept.is_empty() {
            return None;
        }

        if let (Some(taken), false) = (painter.taken, painter.fresh_pictures) {
            if taken {
                self.unread.clear();
            }

            let mut pending = self.unread.clone();
            collapsed(&mut pending, &self.kept);

            if fits {
                self.unread.clone_from(&pending);
                self.kept.clear();

                return Some((Way::Shared, pending));
            }
        }

        if self.drawing {
            return None;
        }

        self.drawing = true;

        Some((Way::Message, std::mem::take(&mut self.kept)))
    }
}

#[test]
fn frames_go_where_the_script_sent_them() {
    let mut dice = Dice::new(35);
    let mut script = Script::default();
    let mut page = PageLoop::new();

    for number in 0..STEPS {
        if dice.chance(300) {
            script.drawing = false;
            page.drawn();
        }

        let frames: Vec<Drawn> = (0..dice.below(3))
            .map(|_| Drawn {
                page: dice.below(3),
                number,
            })
            .collect();
        collapsed(&mut script.kept, &frames);
        page.keep(frames);

        let painter = Painter {
            fresh_pictures: dice.chance(200),
            taken: Some(dice.chance(500)),
        };

        assert_eq!(page.show(painter), script.show(painter, true), "{number}");
    }
}

#[test]
fn without_shared_memory_frames_wait_for_the_painter() {
    let mut page = PageLoop::new();
    let frame = |page, number| Drawn { page, number };
    let painter = Painter {
        fresh_pictures: false,
        taken: None,
    };

    page.keep(vec![frame(1, 0)]);
    assert_eq!(page.show(painter), Some((Way::Message, vec![frame(1, 0)])));

    page.keep(vec![frame(1, 1), frame(2, 2)]);
    page.keep(vec![frame(2, 3)]);
    assert_eq!(page.show(painter), None);

    page.drawn();
    assert_eq!(
        page.show(painter),
        Some((Way::Message, vec![frame(1, 1), frame(2, 3)]))
    );
}

#[test]
fn frames_too_large_for_shared_memory_are_never_lost() {
    let mut page = PageLoop::new();
    let frame = |number| Drawn { page: 1, number };
    let painter = Painter {
        fresh_pictures: false,
        taken: Some(true),
    };

    page.keep(vec![frame(0)]);
    page.show(painter);
    assert_eq!(page.did_not_fit(), Some((Way::Message, vec![frame(0)])));

    page.keep(vec![frame(1)]);
    page.show(painter);
    assert_eq!(page.did_not_fit(), None);

    page.drawn();
    page.show(painter);
    assert_eq!(page.did_not_fit(), Some((Way::Message, vec![frame(1)])));
}

#[test]
fn only_what_people_and_addons_saved_is_kept() {
    for path in [
        "settings.toml",
        "plugin-storage.sqlite",
        "plugin-storage.sqlite-wal",
    ] {
        assert!(is_kept(path), "{path}");
    }

    for path in [
        "plugins/studio.mine/main.lua",
        "internal/astral.debug/main.lua",
        "bytecode/a.luac",
        "discord/store/1/cache.sqlite",
        "launch-guard.toml",
        "plugin-storage.sqlite-shm",
    ] {
        assert!(!is_kept(path), "{path}");
    }
}
