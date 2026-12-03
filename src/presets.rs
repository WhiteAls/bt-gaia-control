// SPDX-License-Identifier: MIT

use crate::{gaia::EqKnobs, settings};
use std::{
    io,
    path::{Path, PathBuf},
};

pub const STOCK_GAINS: [[f64; 3]; 7] = [
    [0.0, 0.0, 0.0],
    [0.0, 3.0, 0.0],
    [0.0, 2.0, 3.0],
    [2.0, -2.0, 2.0],
    [3.0, 2.0, 0.0],
    [-2.0, 0.0, 1.0],
    [0.7, 1.2, -2.2],
];

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Preset {
    pub name: String,
    pub eq: EqKnobs,
}

pub fn path() -> Option<PathBuf> {
    settings::data_path("presets.json")
}

pub fn load(path: &Path) -> io::Result<Vec<Preset>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let presets: Vec<Preset> = serde_json::from_slice(&bytes)?;
    let valid = presets.iter().all(|p| {
        !p.name.trim().is_empty() && p.eq.gains.iter().all(|g| (-6.0..=6.0).contains(g))
    });
    if !valid {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid preset"));
    }
    Ok(presets)
}

pub fn save(path: &Path, presets: &[Preset]) -> io::Result<()> {
    settings::save_json(path, presets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_replaces_and_reloads_presets() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("app/presets.json");
        assert!(load(&path).unwrap().is_empty());
        let expected = vec![Preset {
            name: "Evening".into(),
            eq: EqKnobs {
                gains: [0.7, -1.2, 6.0],
                boost: true,
            },
        }];
        save(&path, &expected).unwrap();
        assert_eq!(load(&path).unwrap(), expected);
        save(&path, &[]).unwrap();
        assert!(load(&path).unwrap().is_empty());
    }
}
