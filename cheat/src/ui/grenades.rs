use std::collections::HashMap;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use shared::Weapon;
use uuid::Uuid;

use crate::{
    config::{BASE_PATH, files},
    constants::GRENADE_FILE_NAME,
};

pub type GrenadeList = HashMap<String, Vec<Grenade>>;

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Grenade {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub position: Vec3,
    pub view_angles: Vec2,
    pub weapon: Weapon,
    #[serde(default)]
    pub modifiers: GrenadeModifiers,
}

impl Grenade {
    pub fn new() -> Self {
        Self {
            id: Uuid::new_v4(),
            ..Default::default()
        }
    }

    //shared molotov and incendiary lineups
    pub fn matches(&self, held: &Weapon) -> bool {
        self.weapon == *held
            || matches!(
                (&self.weapon, held),
                (Weapon::Molotov, Weapon::Incendiary) | (Weapon::Incendiary, Weapon::Molotov)
            )
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct GrenadeModifiers {
    pub jump: bool,
    pub duck: bool,
    pub run: bool,
}

pub fn read_grenades() -> GrenadeList {
    let path = BASE_PATH.join(GRENADE_FILE_NAME);
    if !path.exists() {
        utils::info!("no grenade list found");
    }
    files::load("grenade list", &path, |text| {
        serde_json::from_str(text).map_err(|err| err.to_string())
    })
}

pub fn write_grenades(grenades: &GrenadeList) {
    files::store(
        "grenade list",
        &BASE_PATH.join(GRENADE_FILE_NAME),
        serde_json::to_string(grenades).map_err(|err| err.to_string()),
    );
}
