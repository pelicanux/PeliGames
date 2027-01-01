//! Domain and persistence of the launcher. No GUI runtime is linked here.
pub mod battle_net;
pub mod config;
mod document_portal;
pub mod external_launchers;
pub mod external_settings;
pub mod installation_layout;
pub mod installation_validation;
pub mod library;
pub mod paths;
pub mod playtime;
pub mod steam;
#[path = "steam_installation.rs"]
pub mod steam_installation;
pub mod steam_shortcut;

pub mod installation_destination;
pub mod installation_paths;
pub mod installation_records;
pub mod installation_registry;
pub mod runners;

pub mod proton_manager;

pub mod openbattlenet;
pub mod openrgb;

pub mod connections;
pub mod matrix;

pub mod discord_presence;
#[path = "../../launch-runtime/src/release_features.rs"]
pub mod release_features;
#[path = "../../launch-runtime/src/discord_socket.rs"]
pub mod discord_socket;

mod audio_output;
mod synth;
pub mod opening;
pub mod navigation_sound;
pub mod notification_sound;

pub mod maintenance;

pub mod update_channel;

pub mod appimage;
pub mod bounded_logs;
pub mod gpu;
pub mod mangohud_config;
pub mod mangohud_install;
pub mod mangohud_presets;
pub mod mangohud_root;
pub mod mangohud_runtime;
pub mod pelinstall;

pub mod achievements;
pub mod achievement_sound;
pub mod advanced_settings;
pub mod desktop_shortcuts;
pub mod executable_icon;
mod executable_strings;
pub mod execution;
pub mod execution_registry;
pub mod game_activity;
pub mod game_copies;
pub mod game_installation;
mod launcher_download;
pub mod launcher_games;
pub mod launcher_program;
pub mod game_logs;
pub mod game_overlay;
pub mod game_profiles;
pub mod game_reset;
pub mod game_settings;
pub mod game_title;
pub mod installation_targets;
pub mod launch_command;
pub mod launch_environment;
pub mod launch_profiles;
pub mod mangohud_benchmarks;
pub mod umu_manager;
pub mod uninstall;

pub mod artwork;

pub mod store_artwork;

pub mod legacy_artwork;

pub mod analyzer;
pub mod game_info_cache;
pub mod upscalers;

pub mod release_date;
pub mod linux_support;

pub mod launcher_updates;

pub mod addon_launch;
pub mod addon_store;

pub mod reports;
pub mod storage;

mod game_executable;
mod pe_resources;
mod pe_imports;
pub mod game_mod_paths;

mod prefix_preparation;
pub mod prefix_processes;
pub mod process_identity;
pub mod prefix_repair;
pub mod removed_destination;
pub mod wine_tools;

pub mod neon_wave;
