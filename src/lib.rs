pub mod ai_scripts;
pub mod combat_rules;
pub mod join_score;
#[allow(dead_code)]
pub mod data {
    include!(concat!(env!("OUT_DIR"), "/game_data.rs"));
}
pub mod battle;
pub mod battle_anim;
pub mod battle_menu;
pub mod farm;
pub mod field;
pub mod game;
pub mod input;
pub mod intro;
pub mod message;
pub mod naming;
pub mod platform;
pub mod render;
pub mod rng;
pub mod save;
pub mod story;
pub mod text_window;
pub mod world;

pub mod npc;

pub mod shop;

pub mod audio;

pub mod effects;

pub mod walking;

pub mod wipe;

pub mod camera;

pub mod gates;

pub mod arena;
pub mod breeding;
pub mod field_items;
pub mod formation;
pub mod recovery;
pub mod skill_effects;

pub mod cinema;
