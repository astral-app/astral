use crate::clock::Clock;
use crate::ink;
use crate::message::{MEDIA_WIDTH, picture};
use crate::node::{Node, node};
use crate::snapshot::{Poll, PollAnswer, Polling};
use crate::text::{Writing, label};

pub const ANSWER: &str = "poll-answer:";
pub const PRIMARY: &str = "poll-vote-";
pub const RESULTS: &str = "poll-show-results:";
pub const REMOVE: &str = "poll-remove:";
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const RADIUS: f64 = 8.0;
const INSET: f32 = 16.0;
const ROW: f64 = 48.0;
const MARK: f64 = 24.0;
const ICON: f64 = 24.0;
const BUTTON: f64 = 32.0;
const WINNER: u32 = 0xff23_a55a;
const WHOLE: f64 = 100.0;

fn plural(count: u64) -> String {
    if count == 1 {
        "1 vote".to_owned()
    } else {
        format!("{count} votes")
    }
}

fn left(poll: &Poll, clock: &Clock<'_>) -> String {
    let rest = poll.ends_ms - clock.now_ms;

    if poll.is_closed || rest <= 0 {
        "Poll closed".to_owned()
    } else if rest >= DAY_MS {
        format!("{}d left", rest / DAY_MS)
    } else if rest >= HOUR_MS {
        format!("{}h left", rest / HOUR_MS)
    } else if rest >= MINUTE_MS {
        format!("{}m left", rest / MINUTE_MS)
    } else {
        "< 1m left".to_owned()
    }
}

fn mark(is_on: bool, is_square: bool) -> Node {
    let tick = is_on
        .then(|| picture("res://ic_mana_checkmark_small", 16.0, 16.0, 0.0).set("tint", ink::WHITE));

    node("view")
        .set("direction", "row")
        .set("width", MARK)
        .set("height", MARK)
        .set("align", "center")
        .set("justify", "center")
        .set("radius", if is_square { 6.0 } else { 9999.0 })
        .set("background", if is_on { ink::BLURPLE } else { 0 })
        .set("borderColor", if is_on { ink::BLURPLE } else { ink::MUTED })
        .set("borderWidth", 1.2)
        .maybe(tick)
}

fn bar(color: u32, percent: u64) -> Node {
    node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("width", "fill")
        .set("height", "fill")
        .with(
            node("view")
                .set("height", "fill")
                .set("flex", percent as f64 / WHOLE)
                .set("background", color)
                .set("radius", RADIUS),
        )
        .with(node("view").set("flex", 1.0 - percent as f64 / WHOLE))
}

fn words(answer: &PollAnswer) -> Node {
    label(answer.text.clone(), 14.0, 600, 18.0, ink::NORMAL)
        .set("flex", 1.0)
        .set("maxLines", 3)
}

fn tally(answer: &PollAnswer) -> Node {
    node("view")
        .set("direction", "column")
        .set("align", "end")
        .with(label(
            format!("{}%", answer.percent),
            14.0,
            700,
            18.0,
            ink::NORMAL,
        ))
        .with(label(plural(answer.votes), 12.0, 400, 16.0, ink::SUBTLE))
}

fn answer_row(message: &str, poll: &Poll, answer: &PollAnswer, polling: &Polling) -> Node {
    let shows_results = polling.shows_results(message, poll);
    let is_picked = polling.is_picked(message, answer.id);
    let is_winner = poll.is_closed && poll.leads(answer);
    let color = if is_winner { WINNER } else { ink::BLURPLE };

    let outline = if is_winner || answer.voted || (is_picked && !shows_results) {
        color
    } else {
        ink::LINE
    };

    let fill = if answer.voted || is_winner {
        ink::faint(color) | 0x4d00_0000
    } else {
        ink::SELECTED
    };

    let end = if shows_results {
        tally(answer)
    } else {
        mark(is_picked, poll.takes_several)
    };

    let inside = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 8.0)
        .set("width", "fill")
        .set("minHeight", ROW)
        .set("padding", [12.0, 6.0, 12.0, 6.0])
        .maybe((!answer.icon.is_empty()).then(|| picture(&answer.icon, ICON, ICON, 0.0)))
        .with(words(answer))
        .maybe((shows_results && answer.voted).then(|| mark(true, false)))
        .with(end);
    let drawn = node("stack")
        .set("width", "fill")
        .set("background", ink::TILE_FAINT)
        .set("radius", RADIUS)
        .set("borderCurve", "continuous")
        .set("borderColor", outline)
        .set("borderWidth", 1.0)
        .set("clip", true)
        .set(
            "role",
            if poll.takes_several {
                "checkbox"
            } else {
                "radio"
            },
        )
        .set("accessibilityLabel", answer.text.clone())
        .set("accessibilityChecked", is_picked || answer.voted)
        .set(
            "accessibilityId",
            format!("{ANSWER}{message}:{}", answer.id),
        )
        .maybe((shows_results && answer.percent > 0).then(|| bar(fill, answer.percent)))
        .with(inside);

    if shows_results {
        drawn
    } else {
        drawn.set("pressFeedback", "none").on(&["press"])
    }
}

fn text_button(id: String, name: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("height", BUTTON)
        .set("role", "button")
        .set("accessibilityLabel", name.to_owned())
        .set("accessibilityId", id)
        .on(&["press"])
        .with(label(name.to_owned(), 14.0, 600, 18.0, ink::LINK))
}

fn vote_button(message: &str, is_ready: bool) -> Node {
    let button = node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("height", BUTTON)
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("radius", RADIUS)
        .set("background", ink::BLURPLE)
        .set("role", "button")
        .set("accessibilityLabel", "Vote")
        .set("accessibilityId", format!("{PRIMARY}{message}"))
        .with(label("Vote", 14.0, 600, 18.0, ink::WHITE));

    if is_ready {
        button.on(&["press"])
    } else {
        button
            .set("opacity", 0.5)
            .set("accessibilityDisabled", true)
    }
}

fn actions(message: &str, poll: &Poll, polling: &Polling) -> Vec<Node> {
    if poll.is_closed {
        return Vec::new();
    }

    if poll.is_answered() {
        return vec![text_button(format!("{REMOVE}{message}"), "Remove Vote")];
    }

    let peek = text_button(format!("{RESULTS}{message}"), "Show results");

    if polling.shows_results(message, poll) {
        return vec![vote_button(message, true)];
    }

    vec![peek, vote_button(message, polling.has_picked(message))]
}

fn footer(message: &str, poll: &Poll, writing: &Writing) -> Node {
    let said = format!(
        "{}  •  {}",
        plural(poll.votes()),
        left(poll, &writing.clock)
    );

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 12.0)
        .set("width", "fill")
        .set("minHeight", BUTTON)
        .set("accessibilityId", "poll-footer")
        .with(
            label(said, 12.0, 400, 16.0, ink::SUBTLE)
                .set("flex", 1.0)
                .set("accessibilityId", "poll-votes"),
        )
        .all(actions(message, poll, writing.polling))
}

pub fn card(message: &str, poll: &Poll, writing: &Writing) -> Node {
    let asks = if poll.is_closed {
        "Poll closed"
    } else if poll.takes_several {
        "Select one or more answers"
    } else {
        "Select one answer"
    };

    let answers = poll
        .answers
        .iter()
        .map(|answer| answer_row(message, poll, answer, writing.polling));

    node("view")
        .set("direction", "column")
        .set("align", "stretch")
        .set("width", MEDIA_WIDTH)
        .set("padding", [INSET, INSET, INSET, 12.0])
        .set("gap", 8.0)
        .set("background", ink::CARD)
        .set("radius", RADIUS)
        .set("borderCurve", "continuous")
        .set("borderColor", ink::LINE)
        .set("borderWidth", 1.0)
        .with(
            label(poll.question.clone(), 16.0, 600, 20.0, ink::PRIMARY)
                .set("maxLines", 8)
                .set("role", "header")
                .set("accessibilityId", "poll-question"),
        )
        .with(label(asks, 12.0, 400, 16.0, ink::SUBTLE))
        .all(answers)
        .with(footer(message, poll, writing))
}
