use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::size_text;

use crate::app::ipa_patches::{self, Patches};
use crate::app::ipa_pieces::{self, Pieces};

use crate::app::ipa_recipe::{
    Downloaded, EXTENSION, Failure, Plan, Rebuild, Recipe, SIGNATURE_EXTENSION, SIGNATURE_LIMIT,
    SIZE_LIMIT, decode_signed,
};

use crate::lua::host::platform_call::Call;
use crate::lua::host::platform_flag;
use crate::network::http;
use crate::support::enums::BackgroundWork;
use crate::support::translations::{tr, tr_with};

pub(super) const START: &str = "rebuild.start";
pub(super) const RETRY: &str = "rebuild.retry";
const FOLDER: &str = "astral-update";
const STALE_AFTER: Duration = Duration::from_hours(1);
const PIECES_STALE_AFTER: Duration = Duration::from_hours(3 * 24);

const RETRY_PAUSES: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
];

const WHOLE: u64 = 1000;
const DOWNLOAD_SHARE: u64 = 800;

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

pub use crate::app::ipa_pieces::Origin;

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
        text(&tr_with(
            key,
            &[("size", size_text(ready.left_to_download()))],
        )),
        text(handover),
        button(tr("ASTRAL_REBUILD_START"), START),
    ]
}

fn failure_text(failure: Failure, needed: u64) -> String {
    match failure {
        Failure::Download => tr("ASTRAL_REBUILD_FAILED_DOWNLOAD").to_owned(),
        Failure::Stopped => tr("ASTRAL_REBUILD_FAILED_STOPPED").to_owned(),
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
        Step::Downloading(done, total) => vec![
            text(&downloading_text(done, total)),
            text(tr("ASTRAL_REBUILD_LEAVE")),
        ],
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

    decode_signed(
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

pub fn download(
    plan: &Plan,
    pieces: &Pieces,
    mut fetch: impl FnMut(Origin, &Range<u64>) -> Option<Vec<u8>>,
    mut proceed: impl FnMut(u64) -> bool,
) -> Result<Downloaded, Failure> {
    let mut done = 0;
    let mut downloaded = Downloaded::default();

    let mut saved = |length: u64| {
        done += length;
        proceed(done)
    };

    for (origin, span) in plan.wanted() {
        let part = pieces.fill(origin, &span, &mut fetch, &mut saved)?;

        match origin {
            Origin::Release => downloaded.files.push(part),
            Origin::Patches => downloaded.patches.push(part),
        }
    }

    Ok(downloaded)
}

fn fetch_again<T>(mut fetch: impl FnMut() -> Option<T>, turn: u64) -> Option<T> {
    for pause in RETRY_PAUSES {
        if let Some(fetched) = fetch() {
            return Some(fetched);
        }

        std::thread::sleep(pause);

        if !is_current(turn) {
            return None;
        }
    }

    fetch()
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

impl Ready {
    fn pieces(&self) -> Option<Pieces> {
        Pieces::of(&self.recipe, &self.plan)
    }

    fn left_to_download(&self) -> u64 {
        let saved = self.pieces().map_or(0, |pieces| pieces.saved(&self.plan));

        self.plan.download().saturating_sub(saved)
    }

    fn needed_space(&self) -> u64 {
        needed_space(&self.recipe) + self.left_to_download()
    }
}

struct Work {
    request: u64,
    turn: u64,
    kind: BackgroundWork,
    redraw: Redraw,
}

static WORK: Mutex<Option<Work>> = Mutex::new(None);

fn work() -> MutexGuard<'static, Option<Work>> {
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work_title() -> &'static str {
    tr("ASTRAL_REBUILD_WORK")
}

fn begin_work(turn: u64, redraw: &Redraw) -> u64 {
    let request = crate::lua::host::next_request();
    *work() = Some(Work {
        request,
        turn,
        kind: BackgroundWork::None,
        redraw: redraw.clone(),
    });
    platform_flag(Call::ContinueWork {
        request,
        title: work_title(),
    });

    request
}

fn end_work(request: u64, success: bool) {
    work().take_if(|work| work.request == request);
    platform_flag(Call::EndWork { request, success });
}

pub fn work_started(request: u64, kind: BackgroundWork) -> bool {
    work()
        .as_mut()
        .filter(|work| work.request == request)
        .map(|work| work.kind = kind)
        .is_some()
}

/// Ends the update when the system or the person stopped its background job. The short extra time running
/// out only pauses the app, so the update goes on once Discord is open again.
pub fn work_stopped(request: u64) -> bool {
    let Some(stopped) = work().take_if(|work| work.request == request) else {
        return false;
    };

    if stopped.kind == BackgroundWork::Continued && is_current(stopped.turn) {
        next_turn(Step::Failed(Failure::Stopped, 0));
        (stopped.redraw)();
    }

    true
}

fn report(request: u64, permille: u64, subtitle: &str) {
    platform_flag(Call::ReportWork {
        request,
        title: work_title(),
        permille: i64::try_from(permille).unwrap_or_default(),
        subtitle,
    });
}

fn report_written(request: u64, written: u64, recipe: &Recipe) {
    let entries = recipe.entries.len().max(1) as u64;
    let share = |written: u64| (WHOLE - DOWNLOAD_SHARE) * written / entries;

    if written == 0 || share(written) != share(written - 1) {
        report(
            request,
            DOWNLOAD_SHARE + share(written),
            tr("ASTRAL_REBUILD_BUILDING"),
        );
    }
}

fn downloading_text(done: u64, total: u64) -> String {
    tr_with(
        "ASTRAL_REBUILD_DOWNLOADING",
        &[("done", size_text(done)), ("size", size_text(total))],
    )
}

fn build(
    source: &Source,
    ready: &Ready,
    turn: u64,
    request: u64,
    redraw: &Redraw,
) -> Result<PathBuf, Failure> {
    let Ready {
        recipe,
        plan,
        patch_data,
    } = ready;
    let pieces = ready.pieces().ok_or(Failure::Space)?;
    pieces.prepare()?;
    let folder = turn_folder(turn);
    prepare_folder(&folder, ready.needed_space())?;
    let total = plan.download();
    let parts = download(
        plan,
        &pieces,
        |origin, range| {
            let address = match origin {
                Origin::Release => source.ipa.as_str(),
                Origin::Patches => patch_data.as_deref()?,
            };

            fetch_again(|| http::fetch_range(address, range), turn)
        },
        |done| {
            advance(turn, Step::Downloading(done, total), redraw);
            report(
                request,
                done * DOWNLOAD_SHARE / total.max(1),
                &downloading_text(done, total),
            );
            is_current(turn)
        },
    )?;
    advance(turn, Step::Building, redraw);
    let output = folder.join(&source.file_name);
    let written = Cell::new(0);
    let assembled = recipe.assemble(&source.bundle, plan, &parts, &output, || {
        report_written(request, written.replace(written.get() + 1), recipe);
        !is_current(turn)
    });
    drop(parts);

    if !matches!(assembled, Err(Failure::Stopped | Failure::Space)) {
        pieces.forget();
    }

    assembled.map(|()| output)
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
    let request = begin_work(turn, &redraw);
    crate::support::executor::spawn(move || {
        let built = build(&source, &ready, turn, request, &redraw);

        match &built {
            Ok(ipa) if is_current(turn) => finished(ipa),
            Ok(_) | Err(Failure::Stopped) => {
                let _ = std::fs::remove_dir_all(turn_folder(turn));
            }
            Err(failure) => {
                let _ = std::fs::remove_dir_all(turn_folder(turn));
                let step = Step::Failed(*failure, ready.needed_space());
                advance(turn, step, &redraw);
            }
        }

        end_work(request, built.is_ok());
    });
}

fn remove_stale(folder: &Path, after: Duration) {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|found| found.modified());
    let newest = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| modified(&entry.path()).ok())
        .chain(modified(folder).ok())
        .max();

    if newest.is_some_and(|newest| newest.elapsed().is_ok_and(|age| age > after)) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

pub(super) fn remove_leftovers() {
    remove_stale(&updates_folder(), STALE_AFTER);
    remove_stale(&ipa_pieces::root(), PIECES_STALE_AFTER);
}
