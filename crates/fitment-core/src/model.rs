use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const VEHICLE_FIELD_COUNT: usize = 26;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AcesDocument {
    pub aces_version: Option<String>,
    pub header: Header,
    pub footer: Footer,
    pub apps: Vec<App>,
    #[serde(skip)]
    pub parse_warnings: Vec<ParseWarning>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Header {
    pub company: Option<String>,
    pub sender_name: Option<String>,
    pub sender_phone: Option<String>,
    pub transfer_date: Option<String>,
    pub document_title: Option<String>,
    pub effective_date: Option<String>,
    pub brand_aaia_id: Option<String>,
    pub aces_version: Option<String>,
    pub vcdb_version_date: Option<String>,
    pub pcdb_version_date: Option<String>,
    pub qdb_version_date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Footer {
    pub record_count: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ParseWarning {
    pub line: u32,
    pub column: u32,
    pub byte_offset: u64,
    pub message: String,
    pub app_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct App {
    pub app_id: String,
    pub action: Option<String>,
    pub base_vehicle_id: Option<u32>,
    pub sub_model_id: Option<u32>,
    pub region_id: Option<u32>,
    pub engine_base_id: Option<u32>,
    pub engine_vin_id: Option<u32>,
    pub engine_designation_id: Option<u32>,
    pub engine_version_id: Option<u32>,
    pub fuel_type_id: Option<u32>,
    pub valves_id: Option<u32>,
    pub aspiration_id: Option<u32>,
    pub cylinder_head_type_id: Option<u32>,
    pub transmission_id: Option<u32>,
    pub transmission_control_type_id: Option<u32>,
    pub transmission_num_speeds_id: Option<u32>,
    pub body_type_id: Option<u32>,
    pub body_num_doors_id: Option<u32>,
    pub drive_type_id: Option<u32>,
    pub brake_type_id: Option<u32>,
    pub brake_system_id: Option<u32>,
    pub steering_type_id: Option<u32>,
    pub steering_system_id: Option<u32>,
    pub bed_type_id: Option<u32>,
    pub bed_length_id: Option<u32>,
    pub wheel_base_id: Option<u32>,
    pub front_brake_type_id: Option<u32>,
    pub rear_brake_type_id: Option<u32>,
    pub mfr_body_code_id: Option<u32>,
    pub part_type_id: Option<u32>,
    pub position_id: Option<u32>,
    pub part: Option<String>,
    #[serde(default)]
    pub quantity: Option<String>,
    #[serde(skip)]
    pub invalid_fields: Vec<String>,
    #[serde(skip)]
    pub unrecognized: bool,
    pub brand_label: Option<String>,
    pub brand_aaia_id: Option<String>,
    pub qualifiers: Vec<QualifierRef>,
    pub notes: Vec<NoteRef>,
    pub location: AppLocation,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppLocation {
    pub line: u32,
    pub column: u32,
    pub byte_offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Hash, Eq, PartialEq, Ord, PartialOrd)]
pub struct QualifierRef {
    pub qualifier_id: u32,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Hash, Eq, PartialEq, Ord, PartialOrd)]
pub struct NoteRef {
    pub note_id: Option<u32>,
    pub text: Option<String>,
}

impl App {
    pub fn identity_key(&self) -> String {
        let mut parts = vec![
            self.part.clone().unwrap_or_default(),
            self.base_vehicle_id
                .map(|v| v.to_string())
                .unwrap_or_default(),
            self.part_type_id.map(|v| v.to_string()).unwrap_or_default(),
            self.position_id.map(|v| v.to_string()).unwrap_or_default(),
        ];
        for q in &self.qualifiers {
            parts.push(format!(
                "{}:{}",
                q.qualifier_id,
                q.text.as_deref().unwrap_or("")
            ));
        }
        parts.join("|")
    }

    pub fn vehicle_attributes(&self) -> BTreeMap<&'static str, Option<u32>> {
        BTreeMap::from(self.vehicle_fields())
    }

    pub(crate) fn vehicle_fields(&self) -> [(&'static str, Option<u32>); VEHICLE_FIELD_COUNT] {
        [
            ("sub_model_id", self.sub_model_id),
            ("engine_base_id", self.engine_base_id),
            ("engine_vin_id", self.engine_vin_id),
            ("engine_designation_id", self.engine_designation_id),
            ("engine_version_id", self.engine_version_id),
            ("fuel_type_id", self.fuel_type_id),
            ("valves_id", self.valves_id),
            ("aspiration_id", self.aspiration_id),
            ("cylinder_head_type_id", self.cylinder_head_type_id),
            ("transmission_id", self.transmission_id),
            (
                "transmission_control_type_id",
                self.transmission_control_type_id,
            ),
            (
                "transmission_num_speeds_id",
                self.transmission_num_speeds_id,
            ),
            ("body_type_id", self.body_type_id),
            ("body_num_doors_id", self.body_num_doors_id),
            ("drive_type_id", self.drive_type_id),
            ("brake_type_id", self.brake_type_id),
            ("brake_system_id", self.brake_system_id),
            ("steering_type_id", self.steering_type_id),
            ("steering_system_id", self.steering_system_id),
            ("bed_type_id", self.bed_type_id),
            ("bed_length_id", self.bed_length_id),
            ("wheel_base_id", self.wheel_base_id),
            ("front_brake_type_id", self.front_brake_type_id),
            ("rear_brake_type_id", self.rear_brake_type_id),
            ("mfr_body_code_id", self.mfr_body_code_id),
            ("region_id", self.region_id),
        ]
    }

    pub fn overlap_group_key(&self) -> Option<String> {
        let part = self.part.as_ref()?;
        let bv = self.base_vehicle_id?;
        let pt = self.part_type_id?;
        Some(format!("{part}|{bv}|{pt}"))
    }

    pub fn cnc_group_key(&self) -> Option<String> {
        let base = self.overlap_group_key()?;
        let mut qids: Vec<u32> = self.qualifiers.iter().map(|q| q.qualifier_id).collect();
        qids.sort_unstable();
        let qstr = qids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        Some(format!("{base}|{qstr}"))
    }
}
