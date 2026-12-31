use astral_core::app::host::{Bridge, Reply, Request};
use astral_core::support::playing::{Sound, Stop};
use jni::JavaVM;

#[cfg(target_os = "android")]
const LOG_INFO: core::ffi::c_int = 4;

const LOG_TAG: &core::ffi::CStr = c"astral";

#[cfg(target_os = "android")]
unsafe extern "C" {
    fn __android_log_write(
        priority: core::ffi::c_int,
        tag: *const core::ffi::c_char,
        text: *const core::ffi::c_char,
    ) -> core::ffi::c_int;
}

#[cfg(target_os = "android")]
pub fn log(line: &str) {
    let Ok(text) = std::ffi::CString::new(line.replace('\0', " ")) else {
        return;
    };

    unsafe { __android_log_write(LOG_INFO, LOG_TAG.as_ptr(), text.as_ptr()) };
}

#[cfg(not(target_os = "android"))]
pub fn log(line: &str) {
    eprintln!("{}: {line}", LOG_TAG.to_string_lossy());
}

pub struct JniBridge {
    vm: JavaVM,
}

impl JniBridge {
    pub fn new(vm: JavaVM) -> JniBridge {
        JniBridge { vm }
    }
}

fn java_value<T>(
    env: &mut jni::Env,
    operation: &str,
    outcome: jni::errors::Result<T>,
) -> Option<T> {
    match outcome {
        Ok(value) => Some(value),
        Err(error) => {
            let described = crate::runtime::java::describe_failure(env, &error);
            log(&format!("Failed to {operation}: {described}"));
            None
        }
    }
}

impl JniBridge {
    fn vm_handle(&self) -> Option<JavaVM> {
        Some(self.vm.clone())
    }

    fn with_env<T>(&self, work: impl FnOnce(&mut jni::Env) -> T) -> Option<T> {
        crate::runtime::java::attached(&self.vm, work).ok()
    }

    fn flag_from(&self, work: impl FnOnce(&mut jni::Env) -> jni::errors::Result<bool>) -> Reply {
        let flag = self.with_env(|env| {
            let outcome = work(env);
            java_value(env, "answer a host request", outcome)
        });

        Reply::Flag(flag.flatten().unwrap_or(false))
    }

    fn run(&self, work: impl FnOnce(&mut jni::Env) -> jni::errors::Result<()>) -> Reply {
        self.flag_from(|env| work(env).map(|()| true))
    }

    pub fn invoke_host(&self, frame: &[u8]) -> bool {
        self.with_env(|env| crate::phoenix::guest_host::invoke_host(env, frame))
            .unwrap_or(false)
    }

    pub fn send_view_event(&self, event: &[u8]) -> bool {
        self.with_env(|env| crate::phoenix::guest_host::send_event(env, event))
            .unwrap_or(false)
    }

    pub fn invoke_host_answered(&self, frame: &[u8]) -> Option<Vec<u8>> {
        self.with_env(|env| crate::phoenix::guest_host::invoke_host_answered(env, frame))
            .flatten()
    }

    fn done(&self, work: impl FnOnce(&mut jni::Env) -> jni::errors::Result<()>) -> Reply {
        match self.run(work) {
            Reply::Flag(false) => Reply::Flag(false),
            _ => Reply::Done,
        }
    }
}

impl Bridge for JniBridge {
    fn deliver(&self, bytes: &[u8]) {
        let ops = bytes.to_vec();
        self.run(|env| crate::phoenix::guest_host::deliver(env, ops));
    }

    fn log(&self, line: &str) {
        log(line);
    }

    fn wake_tweens(&self) {
        self.run(crate::phoenix::guest_host::wake_tweens);
    }

    fn request(&self, request: Request) -> Reply {
        match request {
            Request::ShowAlert { title, message } => self.run(|env| {
                crate::interface::dialogs::alert(env, title.to_owned(), message.to_owned())
            }),
            Request::ShowTooltip { text } => {
                Reply::Flag(crate::interface::tooltips::show(&self.vm, text.to_owned()))
            }
            Request::Announce { text } => {
                self.run(|env| crate::host::system_actions::announce(env, text.to_owned()))
            }
            Request::ReadSecret { name } => Reply::Text(
                self.with_env(|env| crate::host::plugin_secrets::read(env, name))
                    .flatten(),
            ),
            Request::WriteSecret { name, value } => Reply::Flag(
                self.with_env(|env| crate::host::plugin_secrets::write(env, name, value))
                    .unwrap_or(false),
            ),
            Request::TriggerHaptic { strength } => {
                self.run(|env| crate::host::system_actions::trigger_haptic(env, strength))
            }
            Request::PlayHaptics { events } => {
                self.flag_from(|env| crate::host::system_actions::haptic_pattern(env, events))
            }
            Request::WriteClipboard { value } => {
                self.run(|env| crate::host::system_actions::copy_text(env, value.to_owned()))
            }
            Request::WriteClipboardImage { data, mime } => {
                self.flag_from(|env| crate::host::system_actions::copy_image(env, data, mime))
            }
            Request::ReadClipboard => Reply::Text(
                self.with_env(|env| {
                    let pasted = crate::host::system_actions::paste_text(env);
                    java_value(env, "read the clipboard", pasted)
                })
                .flatten()
                .flatten(),
            ),
            Request::OpenUrl { url } => {
                self.run(|env| crate::host::system_actions::open_url(env, url.to_owned()))
            }
            Request::OpenFirstUrl { urls } => {
                self.run(|env| crate::host::system_actions::open_first_url(env, urls.to_vec()))
            }
            Request::Notify { delay_ms, notice } => {
                self.run(|env| crate::host::notifications::notify(env, delay_ms, notice.clone()))
            }
            Request::Speak {
                rate_permille,
                text,
                language,
                sound,
            } => self.run(|env| {
                let utterance = crate::host::audio::Utterance {
                    rate_permille,
                    text: text.to_owned(),
                    language: language.to_owned(),
                };

                crate::host::audio::speak(env, Sound::clone(sound), utterance)
            }),
            Request::PlaySound {
                volume_permille,
                path,
                sound,
            } => self.run(|env| {
                crate::host::audio::play_sound(
                    env,
                    Sound::clone(sound),
                    volume_permille,
                    path.to_owned(),
                )
            }),
            Request::PlayScore { score } => self.run(|env| crate::host::score::play(env, score)),
            Request::StopAudio { stop } => {
                self.run(|env| crate::host::audio::stop(env, Stop::clone(stop)));
                Reply::Done
            }
            Request::WebAuth {
                request,
                url,
                callback_url,
            } => self.run(|env| {
                crate::host::web_auth::open(env, request, url.to_owned(), callback_url.to_owned())
            }),
            Request::CancelWebAuth { request } => {
                self.done(|env| crate::host::web_auth::cancel(env, request))
            }
            Request::Confirm { request, question } => self.run(|env| {
                crate::interface::dialogs::confirm(
                    env,
                    request,
                    crate::interface::dialogs::ConfirmText::of(question),
                )
            }),
            Request::OpenSheet { sheet, spec } => {
                self.run(|env| crate::interface::plugin_sheet::open(env, sheet, spec))
            }
            Request::UpdateSheet { sheet, spec } => {
                self.done(|env| crate::interface::plugin_sheet::update(env, sheet, spec))
            }
            Request::CloseSheet { sheet } => {
                self.done(|env| crate::interface::plugin_sheet::close(env, sheet))
            }
            Request::PickFile {
                request,
                extensions,
            } => self.run(|env| {
                crate::interface::documents::pick_file(env, request, extensions.to_owned())
            }),
            Request::PinShortcut { title, url, icon } => {
                self.flag_from(|env| crate::host::shortcuts::pin(env, title, url, icon))
            }
            Request::PickPhoto { request, max_side } => {
                self.run(|env| crate::interface::capture::pick_photo(env, request, max_side))
            }
            Request::CapturePhoto {
                request,
                front,
                max_side,
            } => self.run(|env| crate::interface::capture::photo(env, request, front, max_side)),
            Request::RecordAudio { request, seconds } => {
                self.run(|env| crate::interface::capture::record(env, request, seconds))
            }
            Request::StopRecording { request } => {
                self.run(|env| crate::interface::capture::stop(env, request))
            }
            Request::CancelCapture { request } => {
                self.done(|env| crate::interface::capture::cancel(env, request))
            }
            Request::CancelFilePick { request } => {
                self.done(|env| crate::interface::documents::cancel_file_pick(env, request))
            }
            Request::FetchPickedMedia { limit } => {
                if let Some(vm) = self.vm_handle() {
                    crate::host::media_store::fetch_picked(vm, signed(limit));
                }

                Reply::Done
            }
            Request::FindPickedVideo { .. } => Reply::Done,
            Request::IdentifyAt { x, y } => {
                self.flag_from(|env| crate::host::system_actions::identify_at(env, x, y))
            }
            Request::TapAt { x, y, hold } => {
                self.flag_from(|env| crate::host::system_actions::tap_at(env, x, y, hold))
            }
            Request::PressNode {
                identifier,
                prefix,
                after,
                label,
            } => self.flag_from(|env| {
                crate::host::system_actions::press_node(
                    env,
                    identifier.to_owned(),
                    prefix,
                    after,
                    label.to_owned(),
                )
            }),
            Request::InsertComposerText { text, replace } => self.flag_from(|env| {
                crate::host::system_actions::insert_composer_text(env, text.to_owned(), replace)
            }),
            Request::DismissKeyboard => self.run(crate::host::system_actions::dismiss_keyboard),
            Request::TypeText { text } => self.flag_from(|env| {
                crate::host::system_actions::insert_composer_text(env, text.to_owned(), false)
            }),
            Request::DispatchGateway { message } | Request::InjectGateway { message } => {
                let message = message.to_owned();
                self.run(|env| {
                    crate::runtime::java::on_main(env, move |env| {
                        crate::network::gateway_session::dispatch_local(env, &message);
                        Ok(())
                    })
                })
            }
            Request::DispatchGatewayMany { messages } => {
                let messages = messages.to_owned();
                self.run(|env| {
                    crate::runtime::java::on_main(env, move |env| {
                        for message in messages.lines() {
                            crate::network::gateway_session::dispatch_local(env, message);
                        }

                        Ok(())
                    })
                })
            }
            Request::SendGateway { message } => {
                let message = message.to_owned();
                self.run(|env| {
                    crate::runtime::java::on_main(env, move |env| {
                        crate::network::gateway_session::send(env, &message);
                        Ok(())
                    })
                })
            }
            Request::RefreshEmoji | Request::RefreshDecorations => {
                let refreshed = self.done(crate::interface::composer::refresh);
                self.run(crate::phoenix::guest_host::post_pending_updates);
                refreshed
            }
            Request::OpenReport { text, .. } => {
                self.run(|env| crate::host::system_actions::open_report(env, text.to_owned()));
                Reply::Done
            }
            Request::ExportBackup => self.done(crate::interface::documents::export_backup),
            Request::SaveFile { name, contents } => {
                self.done(|env| crate::interface::documents::save_file(env, name, contents))
            }
            Request::ImportBackup => self.done(crate::interface::documents::import_backup),
            Request::RestartGatewaySession => {
                self.with_env(crate::network::gateway_session::restart);
                Reply::Done
            }
            Request::EditText {
                request,
                title,
                value,
                maximum,
                verbatim,
            } => self.run(|env| {
                crate::interface::dialogs::edit_text(
                    env,
                    request,
                    title.to_owned(),
                    value.to_owned(),
                    maximum,
                    verbatim,
                )
            }),
            Request::EnvironmentFacts => {
                let platform = self.with_env(crate::launch::environment_facts::collect);
                Reply::Text(Some(crate::launch::facts::merge(
                    platform.as_deref().unwrap_or("{}"),
                )))
            }
            Request::DiscordRequest {
                request,
                method,
                path,
                body,
            } => match self.vm_handle() {
                Some(vm) => {
                    crate::network::okhttp::send_discord_request(
                        vm,
                        request,
                        method.to_owned(),
                        path.to_owned(),
                        body.to_owned(),
                    );
                    Reply::Done
                }
                None => Reply::Flag(false),
            },
            Request::Screen => Reply::Text(
                self.with_env(crate::interface::screen_geometry::screen)
                    .flatten(),
            ),
            Request::CaptureScreen => Reply::Text(
                self.with_env(crate::interface::screen_geometry::capture)
                    .flatten(),
            ),
            Request::MirrorStart {
                frames_per_second,
                bits_per_second,
                longest_side,
            } => match self.vm_handle() {
                Some(vm) => self.flag_from(|env| {
                    crate::interface::screen_mirror::start(
                        env,
                        vm,
                        frames_per_second,
                        bits_per_second,
                        longest_side,
                    )
                }),
                None => Reply::Flag(false),
            },
            Request::MirrorStop => {
                crate::interface::screen_mirror::stop();
                Reply::Done
            }
            Request::EditMedia { request, url } => match self.vm_handle() {
                Some(vm) => {
                    crate::interface::media_editor::edit(vm, request, url.to_owned());
                    Reply::Flag(true)
                }
                None => Reply::Flag(false),
            },
            Request::PickDate { request, question } => {
                self.run(|env| crate::interface::dialogs::pick_date(env, request, question.clone()))
            }
            Request::SetMotion { rate } => Reply::Flag(crate::interface::motion::set_motion(rate)),
            Request::KeepAwake { on } => {
                self.flag_from(|env| crate::interface::window_controls::keep_awake(env, on))
            }
            Request::LinksOpenElsewhere => {
                self.flag_from(crate::host::link_handling::opens_elsewhere)
            }
            Request::InstallPart { path } => {
                self.flag_from(|env| crate::host::part_installer::install(env, path))
            }
            Request::CanCloseUnnoticed => {
                self.flag_from(crate::host::part_installer::can_close_unnoticed)
            }
            Request::OnMeteredNetwork => {
                self.flag_from(crate::host::part_installer::on_metered_network)
            }
            Request::OpenLinkSettings => self.run(crate::host::link_handling::open_settings),
            Request::SilentMode => self.flag_from(crate::interface::window_controls::silent_mode),
            Request::DismissNotifications { dismissal } => {
                self.run(|env| crate::host::notifications::dismiss(env, dismissal.clone()))
            }
            Request::PrivacyScreen { on } => {
                self.flag_from(|env| crate::interface::window_controls::privacy_screen(env, on))
            }
            Request::FpsOverlay { on } => {
                self.flag_from(|env| crate::interface::fps_overlay::show(env, on))
            }
            Request::SetCutout { visible } => {
                self.flag_from(|env| crate::interface::cutout_overlay::set_enabled(env, visible))
            }
            Request::AddToCalendar { entry } => {
                self.flag_from(|env| crate::host::system_actions::add_to_calendar(env, &entry))
            }
            Request::ShareText { text } => {
                self.flag_from(|env| crate::host::system_actions::share_text(env, text))
            }
            Request::FileSavedMedia { album, since_ms } => {
                let filed = self.vm_handle().is_some_and(|vm| {
                    crate::host::media_store::file_saved(vm, album.to_owned(), since_ms)
                });
                Reply::Flag(filed)
            }
            Request::MeasureText {
                text,
                size_permille,
                weight,
            } => Reply::Text(
                self.with_env(|env| {
                    let measured = crate::interface::window_controls::measure_text(
                        env,
                        text,
                        size_permille,
                        weight,
                    );
                    java_value(env, "measure text", measured)
                })
                .flatten(),
            ),
            Request::SetIntents { intents } => {
                self.flag_from(|env| crate::host::shortcuts::publish(env, intents))
            }
            Request::SetAudioRate { .. }
            | Request::SetGlass { .. }
            | Request::CanOpenUrl { .. } => Reply::Flag(false),
            Request::PictureInPicture { width, height } => self.flag_from(|env| {
                crate::interface::picture_in_picture::enter(env, signed(width), signed(height))
            }),
            Request::AppIcons => Reply::Text(
                self.with_env(|env| {
                    let state = crate::host::app_icons::state(env);
                    java_value(env, "read the home screen icons", state)
                })
                .flatten()
                .flatten(),
            ),
            Request::SetAppIcon { name } => {
                self.flag_from(|env| crate::host::app_icons::set(env, name))
            }
            Request::KeepAlive { .. }
            | Request::ContinueWork { .. }
            | Request::ReportWork { .. }
            | Request::EndWork { .. }
            | Request::OfferPick { .. }
            | Request::DismissSheets
            | Request::RefreshSettings
            | Request::AiAvailability
            | Request::AiGenerate { .. }
            | Request::VisionText { .. }
            | Request::SpeechAvailability { .. }
            | Request::SpeechTranscribe { .. }
            | Request::TextEmbeddings { .. }
            | Request::BrowseBridges { .. } => Reply::Unsupported,
        }
    }
}

fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}
