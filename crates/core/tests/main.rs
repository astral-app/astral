mod chunking;
mod content_encoding;
mod dev_relay;
mod discord_sounds;
mod discord_strings;
mod gateway_watchdog;
mod hook_points;
mod http3;
mod install_progress;
mod multipart;
mod sideloader_links;
mod startup_timings;
mod support;

mod arrange;
mod background_launch;
mod background_once;
mod backup;
mod bridge_discovery;
mod byte_search;
mod captured_screen;
mod changelog;
mod client_requests;
mod cloud;
mod cold_decorations;
mod compatible;
mod crash_capture;
mod crash_holds;
mod css_theme;
mod cutout;
mod dependencies;
mod dex;
mod discord_cache;
mod discord_identity;
mod discord_settings_override;
mod disk_full;
mod dns_fallback;
mod env_report;
mod environment;
mod event_stream;
mod executor;
mod file_pick;
mod fonts;
mod format;
mod frame_blame;
mod gate_locate;
mod gateway_url;
mod gateway_zstd;

#[cfg(feature = "highlight")]
mod highlight;

mod hook_cache;
mod host_basics;
mod host_call_links;
mod host_requests;
mod host_send;
mod image_assets;

#[cfg(feature = "graphics")]
mod image_convert;

#[cfg(feature = "graphics")]
mod image_render;

mod inspector;
mod json_bounds;
mod links;
mod locator_chains;
mod lua_host;
mod marketplace;
mod media_save;
mod message_identifiers;
mod metrickit;
mod name_owners;
mod network_policy;
mod notification_log;
mod panic_anchor;
mod pattern_locate;
mod permissions;
mod phoenix_gate;
mod phoenix_sheets;
mod platform_codec;
mod playback;
mod plugin_package;
mod plugin_rollback;
mod plugin_storage;
mod plugins;
mod pressable;
mod properties;
mod read_state;
mod reducer_table;
mod reports;
mod repositories;
mod reviews;
mod revocations;
mod rich;
mod search_rank;
mod secret_mask;
mod serde_layout;
mod settings_layout;
mod settings_store;
mod sheet_text;
mod signature_cache;
mod sigstore;
mod star_prompt;
mod sticker_identifiers;

#[cfg(feature = "graphics")]
mod svg_png;

mod theme_editor;
mod toasts;
mod tooltip_placement;
mod trace;
mod translations;
mod value_cache;
mod version_order;
mod wire_edit_children;
mod wire_mentions;
mod wire_message_flow;
mod wire_message_text;
mod wire_preview;
mod wire_profile_tabs;
mod wire_removed_subtrees;
mod wire_replay;
mod wire_rewrites;
mod wire_state;
