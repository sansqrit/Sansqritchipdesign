//! The `.sqc` file: one JSON document that holds a design, the process it was made for and where it comes from.
//! See docs/SQC_FORMAT.md.
use crate::{ChipError, Design, Pdk, Result};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "sansqrit-chip";
pub const VERSION: &str = "1.0";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub what: String,
    pub value: String,
    /// Address of the publication that states it.
    pub source: String,
}
/// Background of a design. Everything here is information for people; nothing is used in calculations.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct About {
    pub summary: String,
    pub organization: String,
    pub year: u32,
    pub modality: String,
    /// "reconstruction" of a published device, "concept", or "" for a user's own design.
    pub origin: String,
    pub published: Vec<Fact>,
    /// How this design differs from the real device.
    pub differences: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sqc {
    pub format: String,
    pub sqc_version: String,
    #[serde(default)]
    pub created_with: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
    pub design: Design,
    /// The process travels with the design so that the file opens on any computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Pdk>,
    /// Digest of the design. Leave it out when you write or edit a file by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design_sha256: Option<String>,
}

impl Sqc {
    pub fn new(design: Design, process: Option<Pdk>, about: Option<About>) -> Sqc {
        Sqc { format: FORMAT.into(), sqc_version: VERSION.into(), created_with: format!("sansqrit-chip {}", env!("CARGO_PKG_VERSION")), about, design_sha256: Some(design.digest()), design, process }
    }
    /// Reads a `.sqc` file, and also a bare design file from earlier versions.
    pub fn from_text(s: &str) -> Result<Sqc> {
        let s = s.trim_start_matches('\u{feff}');
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| ChipError::Invalid(format!("not a readable .sqc file: {e}")))?;
        if v.get("format").is_none() && v.get("schema_version").is_some() {
            return Ok(Sqc::new(Design::from_json(s)?, None, None));
        }
        if v["format"] != FORMAT {
            return Err(ChipError::Unsupported("this is not a Sansqrit chip file: \"format\" must be \"sansqrit-chip\"".into()));
        }
        if v["sqc_version"].as_str().and_then(|x| x.split('.').next()) != Some("1") {
            return Err(ChipError::Unsupported(format!("sqc version {}; this build reads 1.x", v["sqc_version"])));
        }
        let f: Sqc = serde_json::from_value(v).map_err(|e| ChipError::Invalid(e.to_string()))?;
        f.design.validate()?;
        if let Some(p) = &f.process {
            p.validate()?;
            if (&p.id, &p.revision) != (&f.design.process.id, &f.design.process.revision) {
                return Err(ChipError::Invalid(format!("the file contains process {} revision {}, but the design uses {} revision {}", p.id, p.revision, f.design.process.id, f.design.process.revision)));
            }
        }
        if f.design_sha256.as_ref().is_some_and(|d| *d != f.design.digest()) {
            return Err(ChipError::Invalid("the design was changed after the file was written. If you edited it on purpose, delete the design_sha256 line and open it again".into()));
        }
        Ok(f)
    }
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data serialises") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_edits_and_foreign_files() {
        let f = Sqc::new(Design::blank("p", "P", 5000.0, 5000.0), Some(Pdk::demo()), Some(About { summary: "s".into(), ..Default::default() }));
        let t = f.to_text();
        let g = Sqc::from_text(&t).unwrap();
        assert_eq!((g.design.digest(), g.about), (f.design.digest(), f.about.clone()));
        let edited = t.replace("\"width\": 5000.0", "\"width\": 6000.0");
        assert!(Sqc::from_text(&edited).unwrap_err().to_string().contains("design_sha256"));
        let mut v: serde_json::Value = serde_json::from_str(&edited).unwrap();
        v.as_object_mut().unwrap().remove("design_sha256");
        assert_eq!(Sqc::from_text(&v.to_string()).unwrap().design.die.width, 6000.0);
        // a design file of earlier versions still opens
        assert!(Sqc::from_text(&serde_json::to_string(&f.design).unwrap()).unwrap().process.is_none());
        for bad in ["", "{}", "[1]", "{\"format\":\"other\"}", "{\"format\":\"sansqrit-chip\",\"sqc_version\":\"2.0\"}"] {
            assert!(Sqc::from_text(bad).is_err(), "{bad}");
        }
        let mut wrong = f.clone();
        wrong.process = Some(Pdk::hybrid());
        assert!(Sqc::from_text(&wrong.to_text()).is_err());
    }
}
