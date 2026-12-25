use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::size_text;

use crate::app::ipa_patches::{self, Patches};

use crate::app::ipa_recipe::{
    Downloaded, EXTENSION, Failure, Part, Plan, Recipe, SIGNATURE_EXTENSION, SIGNATURE_LIMIT,
    SIZE_LIMIT,
};

use crate::network::http;
use crate::support::translations::{tr, tr_with};

pub(super) const START: &str = "rebuild.start";
pub(super) const RETRY: &str = "rebuild.retry";
const FOLDER: &str = "astral-update";
const CHUNK: u64 = 2 << 20;
const STALE_AFTER: Duration = Duration::from_hours(1);

#[derive(Clone)]
pub struct Source {
    pub ipa: String,
    pub file_name: String,
    pub bundle: PathBuf,
    pub discord_build: String,
}

#[derive(Clone)]
pub struct Ready {
    recipe: Arc<Recipe>,
    plan: Arc<Plan>,
    patch_data: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Release,
    Patches,
}

#[derive(Clone)]
enum Step {
    Checking,
    Ready(Ready),
    NewDiscord(u64),
    Downloading(u64, u64),
    Building,
    Failed(Failure, u64),
}

struct Job {
    turn: u64,
    step: Step,
}

static JOB: Mutex<Job> = Mutex::new(Job {
    turn: 0,
    step: Step::Checking,
});

type Redraw = Arc<dyn Fn() + Send + Sync>;

fn job() -> MutexGuard<'static, Job> {
    JOB.lock().unwrap_or_else(PoisonError::into_inner)
}

fn next_turn(step: Step) -> u64 {
    let mut job = job();
    job.turn += 1;
    job.step = step;
    job.turn
}

fn is_current(turn: u64) -> bool {
    job().turn == turn
}

fn advance(turn: u64, step: Step, redraw: &Redraw) {
    {
        let mut job = job();

        if job.turn != turn {
            return;
        }

        job.step = step;
    }

    redraw();
}

pub(super) fn stop() {
    next_turn(Step::Checking);
}

pub(super) fn needs_full_download() -> bool {
    matches!(job().step, Step::NewDiscord(_) | Step::Failed(..))
}

pub(super) fn is_ready() -> bool {
    matches!(job().step, Step::Ready(_))
}

pub(super) fn is_working() -> bool {
    matches!(job().step, Step::Downloading(..) | Step::Building)
}

fn text(content: &str) -> Value {
    json!({"type": "text", "text": content, "color": "muted"})
}

fn button(label: &str, action: &str) -> Value {
    json!({"type": "buttons", "buttons": [{"label": label, "action": action, "style": "primary"}]})
}

fn ready_items(ready: &Ready, handover: &str) -> Vec<Value> {
    let key = if ready.patch_data.is_some() {
        "ASTRAL_REBUILD_READY_NEW_DISCORD"
    } else if ready.plan.lacks_discord_files {
        "ASTRAL_REBUILD_READY_MISSING"
    } else {
        "ASTRAL_REBUILD_READY"
    };

    vec![
        text(&tr_with(key, &[("size", size_text(ready.plan.download()))])),
        text(handover),
        button(tr("ASTRAL_REBUILD_START"), START),
    ]
}

fn failure_text(failure: Failure, needed: u64) -> String {
    match failure {
        Failure::Download | Failure::Stopped => tr("ASTRAL_REBUILD_FAILED_DOWNLOAD").to_owned(),
        Failure::Unsigned => tr("ASTRAL_REBUILD_FAILED_UNSIGNED").to_owned(),
        Failure::Changed => tr("ASTRAL_REBUILD_FAILED_CHANGED").to_owned(),
        Failure::Space => tr_with(
            "ASTRAL_REBUILD_FAILED_SPACE",
            &[("size", size_text(needed))],
        ),
    }
}

pub(super) fn items(handover: &str) -> Vec<Value> {
    let step = job().step.clone();

    match step {
        Step::Checking => vec![text(tr("ASTRAL_REBUILD_CHECKING"))],
        Step::Ready(ready) => ready_items(&ready, handover),
        Step::NewDiscord(size) => vec![text(&tr_with(
            "ASTRAL_REBUILD_NEW_DISCORD",
            &[("size", size_text(size))],
        ))],
        Step::Downloading(done, total) => vec![text(&tr_with(
            "ASTRAL_REBUILD_DOWNLOADING",
            &[("done", size_text(done)), ("size", size_text(total))],
        ))],
        Step::Building => vec![text(tr("ASTRAL_REBUILD_BUILDING"))],
        Step::Failed(failure, needed) => vec![
            text(&failure_text(failure, needed)),
            button(tr("ASTRAL_TRY_AGAIN"), RETRY),
        ],
    }
}

fn signed_recipe(source: &Source) -> Result<Recipe, Failure> {
    let address = format!("{}{EXTENSION}", source.ipa);
    let recipe = http::fetch_redirected(&address, SIZE_LIMIT as u64).ok_or(Failure::Download)?;
    let signature = http::fetch_redirected(
        &format!("{address}{SIGNATURE_EXTENSION}"),
        SIGNATURE_LIMIT as u64,
    )
    .ok_or(Failure::Unsigned)?;

    Recipe::decode_signed(
        crate::app::state::signing_key(),
        &source.file_name,
        &recipe,
        &signature,
    )
    .ok_or(Failure::Unsigned)
}

fn signed_patches(source: &Source) -> Option<Patches> {
    let address = format!("{}{}", source.ipa, ipa_patches::EXTENSION);
    let patches = http::fetch_redirected(&address, SIZE_LIMIT as u64)?;
    let signature = http::fetch_redirected(
        &format!("{address}{SIGNATURE_EXTENSION}"),
        SIGNATURE_LIMIT as u64,
    )?;

    Patches::decode_signed(
        crate::app::state::signing_key(),
        &source.file_name,
        &patches,
        &signature,
    )
}

fn from_other_build(source: &Source, recipe: Recipe) -> Step {
    let size = recipe.ipa_size;

    let ready = signed_patches(source).and_then(|patches| {
        let plan = recipe
            .plan_from_other_build(&source.bundle, &patches)
            .ok()?;
        let (folder, _) = source.ipa.rsplit_once('/')?;

        Some(Ready {
            recipe: Arc::new(recipe),
            plan: Arc::new(plan),
            patch_data: Some(format!("{folder}/{}", patches.data_file)),
        })
    });

    ready.map_or(Step::NewDiscord(size), Step::Ready)
}

fn examine(source: &Source) -> Step {
    let recipe = match signed_recipe(source) {
        Ok(recipe) => recipe,
        Err(failure) => return Step::Failed(failure, 0),
    };

    if recipe.discord_build != source.discord_build {
        return from_other_build(source, recipe);
    }

    match recipe.plan(&source.bundle) {
        Ok(plan) => Step::Ready(Ready {
            recipe: Arc::new(recipe),
            plan: Arc::new(plan),
            patch_data: None,
        }),
        Err(failure) => Step::Failed(failure, 0),
    }
}

pub(super) fn check(source: Source, redraw: Redraw) {
    let turn = next_turn(Step::Checking);
    crate::support::executor::spawn(move || {
        let step = examine(&source);
        advance(turn, step, &redraw);
    });
}

fn chunks(span: &Range<u64>) -> impl Iterator<Item = Range<u64>> + use<> {
    let end = span.end;

    (span.start..end)
        .step_by(CHUNK as usize)
        .map(move |start| start..end.min(start + CHUNK))
}

fn download_spans(
    spans: &[Range<u64>],
    done: &mut u64,
    mut fetch: impl FnMut(&Range<u64>) -> Option<Vec<u8>>,
    mut proceed: impl FnMut(u64) -> bool,
) -> Result<Vec<Part>, Failure> {
    let mut parts = Vec::with_capacity(spans.len());

    for span in spans {
        let mut bytes = Vec::with_capacity((span.end - span.start) as usize);

        for chunk in chunks(span) {
            bytes.extend(fetch(&chunk).ok_or(Failure::Download)?);
            *done += chunk.end - chunk.start;

            if !proceed(*done) {
                return Err(Failure::Stopped);
            }
        }

        parts.push(Part {
            start: span.start,
            bytes,
        });
    }

    Ok(parts)
}

pub fn download(
    plan: &Plan,
    mut fetch: impl FnMut(Origin, &Range<u64>) -> Option<Vec<u8>>,
    mut proceed: impl FnMut(u64) -> bool,
) -> Result<Downloaded, Failure> {
    let mut done = 0;

    Ok(Downloaded {
        files: download_spans(
            &plan.spans,
            &mut done,
            |range| fetch(Origin::Release, range),
            &mut proceed,
        )?,
        patches: download_spans(
            &plan.patch_spans,
            &mut done,
            |range| fetch(Origin::Patches, range),
            &mut proceed,
        )?,
    })
}

fn updates_folder() -> PathBuf {
    crate::support::os::temporary_folder().join(FOLDER)
}

fn turn_folder(turn: u64) -> PathBuf {
    updates_folder().join(turn.to_string())
}

fn needed_space(recipe: &Recipe) -> u64 {
    recipe.ipa_size + recipe.ipa_size / 4
}

fn prepare_folder(folder: &Path, needed: u64) -> Result<(), Failure> {
    let _ = std::fs::remove_dir_all(updates_folder());
    std::fs::create_dir_all(folder).map_err(|_| Failure::Space)?;

    if crate::support::disk_full::free_bytes(folder).is_some_and(|free| free < needed) {
        return Err(Failure::Space);
    }

    Ok(())
}

fn build(source: &Source, ready: &Ready, turn: u64, redraw: &Redraw) -> Result<PathBuf, Failure> {
    let Ready {
        recipe,
        plan,
        patch_data,
    } = ready;
    let folder = turn_folder(turn);
    prepare_folder(&folder, needed_space(recipe))?;
    let total = plan.download();
    let parts = download(
        plan,
        |origin, range| match origin {
            Origin::Release => http::fetch_range(&source.ipa, range),
            Origin::Patches => http::fetch_range(patch_data.as_deref()?, range),
        },
        |done| {
            advance(turn, Step::Downloading(done, total), redraw);
            is_current(turn)
        },
    )?;
    advance(turn, Step::Building, redraw);
    let output = folder.join(&source.file_name);
    recipe.assemble(&source.bundle, plan, &parts, &output, || !is_current(turn))?;

    Ok(output)
}

pub(super) fn start(source: Source, redraw: Redraw, finished: impl FnOnce(&Path) + Send + 'static) {
    let (turn, ready) = {
        let mut job = job();

        let Step::Ready(ready) = job.step.clone() else {
            return;
        };

        job.turn += 1;
        job.step = Step::Downloading(0, ready.plan.download());
        (job.turn, ready)
    };

    redraw();
    crate::support::executor::spawn(move || match build(&source, &ready, turn, &redraw) {
        Ok(ipa) if is_current(turn) => finished(&ipa),
        Ok(_) | Err(Failure::Stopped) => {
            let _ = std::fs::remove_dir_all(turn_folder(turn));
        }
        Err(failure) => {
            let _ = std::fs::remove_dir_all(turn_folder(turn));
            let step = Step::Failed(failure, needed_space(&ready.recipe));
            advance(turn, step, &redraw);
        }
    });
}

pub(super) fn remove_leftovers() {
    let folder = updates_folder();
    let stale = std::fs::metadata(&folder)
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > STALE_AFTER));

    if stale {
        let _ = std::fs::remove_dir_all(&folder);
    }
}
