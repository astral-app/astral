use astral_lint::flow;
use astral_lint::lint::Problem;
use astral_lint::{diff, format, native_insert, repo_sync, syntax, toml_json, toml_update};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{
    BundleRequest, BytecodeRequest, BytecodeSizes, CostRequest, FlowEdits, LintRequest,
    ManifestRequest, PlaceReply, PlaceRequest, PrintInput, addon_signing, bridge_jobs, clip,
    icon_recipe, keyboard, language_server, motion, palette, qr, selector, shader_layers,
    tap_macro, text, theme,
};

#[cfg(feature = "preview")]
use astral_core::lua::host::worker::Order;

#[cfg(feature = "preview")]
use astral_phone::page_loop::{Painter, Shown, Turn};

#[cfg(feature = "preview")]
use astral_phone::requests::{Arrived, Failed, Leaving, Next};

#[cfg(feature = "preview")]
use astral_phone::together::{Added, Difference};

#[cfg(feature = "preview")]
use crate::{
    ClipRequest, DiffRequest, DrawRequest, InputsRequest, LayersRequest, LoadedLottie, LottieFrame,
    LottieLoad, PreviewRequest, ReplayRequest, ScreenRequest, TouchTargetsRequest, UiAuditRequest,
    phone,
};

pub struct Json<T>(pub T);

pub struct Nothing;

pub trait Input: Sized {
    fn read(text: &str) -> Result<Self, String>;
}

impl Input for String {
    fn read(text: &str) -> Result<Self, String> {
        Ok(text.to_owned())
    }
}

impl Input for Nothing {
    fn read(_: &str) -> Result<Self, String> {
        Ok(Self)
    }
}

impl<T: DeserializeOwned> Input for Json<T> {
    fn read(text: &str) -> Result<Self, String> {
        serde_json::from_str(text)
            .map(Self)
            .map_err(|error| error.to_string())
    }
}

#[derive(Serialize)]
struct Answer<T> {
    value: T,
}

fn answer<I: Input, R: Serialize>(
    input: &str,
    handler: impl FnOnce(I) -> Result<R, String>,
) -> Result<String, String> {
    let value = handler(I::read(input)?)?;

    serde_json::to_string(&Answer { value }).map_err(|error| error.to_string())
}

macro_rules! tools {
    ($($(#[$gate:meta])* $name:literal: $input:ty => $reply:ty = $handler:expr;)*) => {
        pub fn run(name: &str, input: &str) -> Result<String, String> {
            match name {
                $($(#[$gate])* $name => answer::<$input, $reply>(input, $handler),)*
                _ => Err(format!("unknown tool {name}")),
            }
        }
    };
}

tools! {
    "format": String => String = |source| Ok(format::format(&astral_lint::consts::fix(&source)));
    "place_edit": Json<PlaceRequest> => PlaceReply = |Json(request)| Ok(crate::place_edit(&request));
    "api_versions": Nothing => Vec<String> = |_| Ok(crate::api_versions());
    "api_needed": String => String = |source| Ok(astral_lsp::introduced::needed(&source).to_owned());
    "api_version": Nothing => Option<String> = |_| Ok(crate::api_version());
    "bytecode": Json<BytecodeRequest> => BytecodeSizes = |Json(request)| crate::bytecode(&request);
    "bundle_lint": Json<BundleRequest> => Vec<String> = |Json(request)| Ok(crate::bundle_lint(&request));
    "manifest_lint": Json<ManifestRequest> => Vec<String> = |Json(request)| Ok(crate::manifest_lint(&request));
    "markdown": String => Value = |source| crate::json_value(&astral_markdown::parse(&source));
    "bridge_job": Json<(String, String, String)> => Option<bridge_jobs::Job> = |Json((path, method, body))| bridge_jobs::job(&path, &method, &body);
    "qr": String => String = |text| qr::svg(&text);
    "git_blob_id": String => String = |text| Ok(repo_sync::blob_id(&text));
    "sync_plan": Json<repo_sync::SyncState> => repo_sync::SyncStep = |Json(state)| Ok(repo_sync::plan(&state));
    "manifest_update": Json<toml_update::ManifestChange> => String = |Json(change)| toml_update::manifest(&change);
    "theme_update": Json<(String, String)> => String = |Json((theirs, ours))| toml_update::theme(&theirs, &ours);
    "native_insert": Json<(String, Map<String, Value>)> => String = |Json((kind, props))| Ok(native_insert::lua(&kind, &props));
    "motion_calls": String => Vec<motion::MotionCall> = |source| Ok(motion::calls(&source));
    "motion_write": Json<motion::MotionEdit> => String = |Json(edit)| motion::write(&edit);
    "tap_macro": Json<Vec<tap_macro::RecordedTap>> => String = |Json(taps)| Ok(tap_macro::skeleton(&taps));
    "diff": Json<(String, String)> => Vec<diff::Line> = |Json((before, after))| Ok(diff::lines(&before, &after));
    "sound_styles": Nothing => Vec<astral_sounds::Style> = |_| Ok(astral_sounds::styles());
    "sound_surprise": Json<u32> => astral_sounds::Sound = |Json(seed)| Ok(astral_sounds::surprise(seed));
    "sound_wav": Json<astral_sounds::SoundRequest> => String = |Json(request)| astral_sounds::wav(&request).map(|file| STANDARD.encode(file));
    "icons_restyled": Json<icon_recipe::RestyleRequest> => std::collections::BTreeMap<String, String> = |Json(request)| Ok(icon_recipe::restyled(&request));
    "handwriting_fonts": Json<astral_handwriting::FontRequest> => Vec<astral_handwriting::DrawnFont> = |Json(request)| astral_handwriting::fonts(&request);
    "handwriting_read": String => Option<astral_handwriting::Drawing> = |file| Ok(STANDARD.decode(file).ok().and_then(|file| astral_handwriting::drawing_in(&file)));
    "indent_after": String => String = |before| Ok(format::indent_after(&before));
    "indent_of": Json<(String, String)> => String = |Json((before, line))| Ok(format::indent_of(&before, &line));
    "lint": Json<LintRequest> => Vec<Problem> = |Json(request)| Ok(crate::lint(request));
    "cost_hints": Json<CostRequest> => Vec<Problem> = |Json(request)| Ok(astral_lint::costs::cost_hints(&request.source, &request.costs));
    "selector_calls": Json<selector::Clicked> => selector::SelectorCalls = |Json(clicked)| Ok(selector::calls(&clicked));
    "highlight": String => Vec<(usize, usize, &'static str)> = |source| Ok(crate::highlight(&source));
    "text_measure": Json<astral_text::Label> => astral_text::MeasuredText = |Json(label)| Ok(text::measure(&label));
    "text_wrap": Json<text::WrapRequest> => Vec<astral_text::Line> = |Json(request)| Ok(text::wrap(&request));
    "text_pack_font": Json<text::PackFont> => () = |Json(font)| { text::pack_font(font); Ok(()) };
    "text_glyphs": Json<astral_text::GlyphRequest> => Option<astral_text::ShapedPiece> = |Json(request)| Ok(astral_text::shape_piece(&request));
    "glyph_field": Json<astral_text::FieldRequest> => Option<astral_text::GlyphField> = |Json(request)| Ok(astral_text::glyph_field(&request));
    "clip_start": Json<clip::ClipStart> => () = |Json(start)| clip::start(&start);
    "clip_frame": Json<clip::ClipFrame> => () = |Json(frame)| clip::frame(&frame);
    "clip_finish": Nothing => clip::Clip = |_| clip::finish();
    "parse": String => Value = |source| crate::json_value(&syntax::parse(&source)?);
    "parse_expression": String => Value = |source| crate::json_value(&syntax::parse_expression(&source)?);
    "print": Json<PrintInput> => String = |Json(request)| Ok(syntax::print(&request.tree, request.source.as_deref()));
    "print_expression": Json<Value> => String = |Json(expression)| crate::print_expression(expression);
    "api_entries": String => Vec<astral_lsp::ApiEntry> = |sdk| Ok(astral_lsp::api_entries(&sdk).into_values().collect());
    "function_by_example": String => Vec<astral_function_finder::Found> = |question| astral_function_finder::find(&question);
    "outline": String => Vec<Value> = |source| Ok(astral_lsp::document_symbols(&source));
    "language_server": Json<Value> => Vec<Value> = |Json(message)| language_server::answer(&message);
    "enum_literals": String => Vec<(String, String)> = |sdk| Ok(crate::enum_literals(&sdk));
    "addon_signature_message": Json<addon_signing::Digests> => addon_signing::SignatureMessage = |Json(digests)| addon_signing::signature_message(digests);
    "addon_signature_document": Json<addon_signing::Signed> => String = |Json(signed)| Ok(addon_signing::signature_document(signed));
    "catalog_with_addon": Json<addon_signing::CatalogChange> => String = |Json(change)| addon_signing::catalog_with_addon(&change);
    "toml_parse": String => Value = |text| toml_json::parse(&text);
    "toml_stringify": Json<Value> => String = |Json(value)| Ok(toml_json::stringify(&value));
    "theme_read": String => theme::Theme = |text| theme::read(&text);
    "theme_write": Json<theme::Theme> => String = |Json(theme)| Ok(theme::write(&theme));
    "theme_preview": Json<theme::PreviewRequest> => theme::Preview = |Json(request)| Ok(theme::preview(&request));
    "palette": Json<palette::PaletteRequest> => palette::Palette = |Json(request)| palette::palette(&request);
    "gradient_presets": String => Vec<palette::GradientPreset> = |text| palette::gradient_presets(&text);
    "keyboard": Json<keyboard::KeyboardRequest> => keyboard::Keyboard = |Json(request)| Ok(keyboard::keyboard(request.platform));
    "keyboard_press": Json<keyboard::Press> => keyboard::Edited = |Json(press)| Ok(keyboard::press(&press));
    "keyboard_hints": String => keyboard::Hints = |before| Ok(keyboard::hints(&before));
    "shader_layers": Nothing => shader_layers::Choices = |_| Ok(shader_layers::choices());
    "shader_layers_read": String => Vec<shader_layers::Layer> = |code| Ok(shader_layers::read(&code));
    "shader_layers_write": Json<Vec<shader_layers::Layer>> => String = |Json(layers)| shader_layers::write(&layers);
    "flow_read": String => flow::Flow = |source| flow::read(&source);
    "flow_apply": Json<FlowEdits> => String = |Json(request)| flow::apply(&request.source, &request.edits);
    "flow_palette": Nothing => Vec<flow::Group> = |_| Ok(flow::palette());

    #[cfg(feature = "preview")]
    "phoenix_preview": Json<PreviewRequest> => Value = |Json(request)| crate::phoenix_preview(&request);
    #[cfg(feature = "preview")]
    "ui_audit": Json<UiAuditRequest> => Vec<Problem> = |Json(request)| crate::ui_audit(&request);
    #[cfg(feature = "preview")]
    "touch_targets": Json<TouchTargetsRequest> => Vec<astral_layout::targets::SmallTarget> = |Json(request)| Ok(crate::touch_targets(&request));
    #[cfg(feature = "preview")]
    "shader_whole": String => String = |paint| astral_core::render::shader::framed(&paint);
    #[cfg(feature = "preview")]
    "shader_inputs": Json<InputsRequest> => Vec<Vec<f32>> = |Json(request)| Ok(crate::shader_inputs(&request));
    #[cfg(feature = "preview")]
    "shader_flashes": Json<ClipRequest> => Vec<astral_core::render::flashing::Flashing> = |Json(request)| crate::shader_flashes(&request);
    #[cfg(feature = "preview")]
    "phoenix_sheet": Json<Value> => Value = |Json(spec)| Ok(astral_core::app::phoenix_preview::sheet_json(&spec));
    #[cfg(feature = "preview")]
    "phoenix_layout": Json<astral_layout::Request> => std::collections::BTreeMap<String, astral_layout::Frame> = |Json(request)| Ok(astral_layout::layout(&request));
    #[cfg(feature = "preview")]
    "phoenix_shown": Json<Value> => Value = |Json(node)| crate::phoenix_shown(&node);
    #[cfg(feature = "preview")]
    "phoenix_styles": Json<astral_layout::Tree> => std::collections::BTreeMap<String, String> = |Json(tree)| Ok(astral_layout::css::styles(&tree));
    #[cfg(feature = "preview")]
    "phoenix_labels": Json<astral_layout::Tree> => std::collections::BTreeMap<String, astral_layout::draw::Label> = |Json(tree)| Ok(astral_layout::draw::labels(&tree));
    #[cfg(feature = "preview")]
    "phoenix_draw": Json<DrawRequest> => astral_layout::draw::Drawing = |Json(request)| Ok(crate::phoenix_draw(&request));
    #[cfg(feature = "preview")]
    "phoenix_layers": Json<LayersRequest> => astral_layout::layers::Layers = |Json(request)| Ok(crate::phoenix_layers(&request));
    #[cfg(feature = "preview")]
    "lottie_load": Json<LottieLoad> => LoadedLottie = |Json(request)| crate::lottie_load(&request);
    #[cfg(feature = "preview")]
    "lottie_frame": Json<LottieFrame> => String = |Json(request)| crate::lottie_frame(&request);
    #[cfg(feature = "preview")]
    "wire_replay": Json<ReplayRequest> => Value = |Json(request)| Ok(astral_core::wire::replay::replay(&request.dump, request.through));
    #[cfg(feature = "preview")]
    "screen_components": Json<ScreenRequest> => Value = |Json(request)| crate::screen_components(&request);
    #[cfg(feature = "preview")]
    "wire_diff": Json<DiffRequest> => Value = |Json(request)| Ok(crate::wire_diff(&request));
    #[cfg(feature = "preview")]
    "phone_start": Json<astral_phone::Setup> => Value = |Json(setup)| phone::start(setup);
    #[cfg(feature = "preview")]
    "phone_boot": Nothing => () = |_| phone::boot();
    #[cfg(feature = "preview")]
    "phone_style": Json<phone::Style> => () = |Json(style)| phone::style(&style);
    #[cfg(feature = "preview")]
    "phone_build_palette": Json<phone::BuildPalette> => phone::PaletteTokens = |Json(chosen)| phone::build_palette(&chosen);
    #[cfg(feature = "preview")]
    "phone_act": Json<Value> => Value = |Json(command)| phone::act(&command);
    #[cfg(feature = "preview")]
    "phone_facts": Nothing => Value = |_| phone::facts();
    #[cfg(feature = "preview")]
    "phone_crawl": Json<phone::Crawl> => Value = |Json(crawl)| phone::crawl(&crawl);
    #[cfg(feature = "preview")]
    "phone_hunt": Json<phone::HuntCommand> => phone::HuntReply = |Json(command)| phone::hunt(command);
    #[cfg(feature = "preview")]
    "phone_pin": Json<phone::PinCommand> => phone::PinReply = |Json(command)| phone::pin(command);
    #[cfg(feature = "preview")]
    "phone_silence": Json<phone::SilenceCommand> => phone::SilenceReply = |Json(command)| phone::silence(command);
    #[cfg(feature = "preview")]
    "phone_addon_test": Json<phone::AddonTestCommand> => () = |Json(command)| phone::addon_test(command);
    #[cfg(feature = "preview")]
    "phone_together": Json<phone::TogetherCommand> => Option<Added> = |Json(command)| phone::lead_or_follow(&command);
    #[cfg(feature = "preview")]
    "together_compare": Json<phone::BothPhones> => Option<Difference> = |Json(both)| Ok(both.compare());
    #[cfg(feature = "preview")]
    "phone_contrast": Nothing => Vec<astral_core::app::ui_audit::ContrastFailure> = |_| phone::contrast();
    #[cfg(feature = "preview")]
    "phone_judge": Json<phone::JudgeCommand> => phone::JudgeReply = |Json(command)| phone::judge(command);
    #[cfg(feature = "preview")]
    "net_leave": Json<Leaving> => Next = |Json(leaving)| Ok(phone::net_leave(&leaving));
    #[cfg(feature = "preview")]
    "net_fail": Json<Failed> => Next = |Json(failed)| Ok(phone::net_fail(&failed));
    #[cfg(feature = "preview")]
    "net_arrive": Json<Arrived> => Next = |Json(arrived)| phone::net_arrive(arrived);
    #[cfg(feature = "preview")]
    "phone_view_as": Json<phone::ViewAs> => () = |Json(view)| phone::view_as(view);
    #[cfg(feature = "preview")]
    "phone_object": Json<phone::ObjectCommand> => phone::ObjectReply = |Json(command)| phone::object(command);
    #[cfg(feature = "preview")]
    "phone_apps": Json<phone::InstalledApps> => () = |Json(installed)| phone::install_apps(installed);
    #[cfg(feature = "preview")]
    "phone_timeline": Json<phone::TimelineCommand> => phone::TimelineReply = |Json(command)| phone::timeline(command);
    #[cfg(feature = "preview")]
    "phone_journal": Json<phone::Recall> => phone::JournalReply = |Json(recall)| phone::journal(recall);
    #[cfg(feature = "preview")]
    "phone_bridge": Json<phone::BridgeRequest> => Vec<Value> = |Json(request)| phone::bridge(&request);
    #[cfg(feature = "preview")]
    "phone_keyboard": Json<f64> => () = |Json(height)| phone::keyboard(height);
    #[cfg(feature = "preview")]
    "phone_came_from": Json<astral_phone::came_from::Question> => Option<astral_phone::came_from::Trail> = |Json(question)| phone::came_from(&question);
    #[cfg(feature = "preview")]
    "phone_why": Json<i64> => astral_phone::Why = |Json(node)| phone::why(node);
    #[cfg(feature = "preview")]
    "phone_event": Json<astral_phone::Input> => bool = |Json(happened)| phone::event(happened);
    #[cfg(feature = "preview")]
    "phone_turn": Json<f64> => Turn = |Json(now_ms)| phone::turn(now_ms);
    #[cfg(feature = "preview")]
    "phone_show": Json<Painter> => Option<Shown> = |Json(painter)| Ok(phone::show(painter));
    #[cfg(feature = "preview")]
    "phone_drawn": Nothing => () = |_| { phone::drawn(); Ok(()) };
    #[cfg(feature = "preview")]
    "phone_did_not_fit": Nothing => Option<Shown> = |_| Ok(phone::did_not_fit());
    #[cfg(feature = "preview")]
    "phone_saving": Json<Vec<String>> => Vec<String> = |Json(paths)| Ok(phone::saving(paths));
    #[cfg(feature = "preview")]
    "run_job": Json<Order> => Value = |Json(order)| phone::run_job(&order);
    #[cfg(feature = "preview")]
    "phone_complete": Json<Value> => () = |Json(answer)| phone::complete(&answer);
    #[cfg(feature = "preview")]
    "phone_dev": Json<Value> => Value = |Json(job)| phone::dev(&job);
    #[cfg(feature = "preview")]
    "phone_data_package": Json<phone::DataPackage> => Value = |Json(package)| Ok(phone::data_package(&package));
    #[cfg(feature = "preview")]
    "phone_har": Json<phone::HarJob> => phone::HarReply = |Json(job)| Ok(phone::har(job));
    #[cfg(feature = "preview")]
    "phone_chaos": Json<phone::ChaosJob> => Option<u64> = |Json(job)| Ok(phone::chaos(&job));
    #[cfg(feature = "preview")]
    "phone_crowd": Json<phone::CrowdJob> => () = |Json(job)| phone::crowd(job);
    #[cfg(feature = "preview")]
    "phone_line": Json<phone::LineJob> => () = |Json(job)| phone::line(&job);
    #[cfg(feature = "preview")]
    "drive_steps": Json<Value> => Vec<Value> = |Json(recording)| Ok(astral_core::app::drive::steps(&recording));
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn the_keyboard_answers_what_the_page_sends() {
        for (name, input) in [
            ("keyboard", r#"{"platform":"ios"}"#),
            ("keyboard_hints", ""),
            (
                "keyboard_press",
                r#"{"does":"type","text":"a","value":"","start":0,"end":0}"#,
            ),
        ] {
            let answer = run(name, input);
            assert!(answer.is_ok(), "{name}: {answer:?}");
        }
    }

    #[test]
    fn a_function_is_found_from_an_example() {
        let answer =
            run("function_by_example", r#""  a " -> "a""#).expect("the example is readable");

        assert!(answer.contains("string.strip"), "{answer}");
    }

    #[test]
    fn helpers_with_a_built_in_twin_get_a_hint() {
        let request = r#"{"source":"local fn trim(text)\n\treturn text:match(\"^%s*(.-)%s*$\")\nend\nprint(trim(\" a \"))\n"}"#;
        let answer = run("lint", request).expect("the request is readable");

        assert!(
            answer.contains("string.strip(text) gave the same answers as trim()"),
            "{answer}"
        );
        assert!(answer.contains("info"), "{answer}");
    }
}
