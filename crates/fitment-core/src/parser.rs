use crate::model::{AcesDocument, App, AppLocation, Header, NoteRef, ParseWarning, QualifierRef};
use anyhow::{Context, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;
use std::path::Path;

pub fn parse_file(path: impl AsRef<Path>) -> Result<AcesDocument> {
    let path = path.as_ref();
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    parse_bytes(&bytes)
}

pub fn parse_bytes(bytes: &[u8]) -> Result<AcesDocument> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(true);

    let mut doc = AcesDocument::default();
    let mut buf = Vec::new();
    let mut in_header = false;
    let mut in_app = false;
    let mut in_footer = false;
    let mut current_app: Option<App> = None;
    let mut current_element = String::new();
    let mut line: u32 = 1;
    let mut column: u32 = 1;

    loop {
        let event = reader
            .read_event_into(&mut buf)
            .with_context(|| format!("XML parse error at line {line}"))?;

        if let Event::Text(ref t) = event {
            update_position_text(t, &mut line, &mut column);
        }

        match event {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                current_element = name.clone();
                let offset = reader.buffer_position();
                match name.as_str() {
                    "ACES" => {
                        if let Some(v) = attr_value(&e, b"version") {
                            doc.aces_version = Some(v);
                        }
                    }
                    "Header" if !in_app && !in_footer => in_header = true,
                    "Footer" if !in_header && !in_app => in_footer = true,
                    "App" if !in_app => {
                        in_app = true;
                        let app_id = attr_value(&e, b"id").unwrap_or_default();
                        let action = attr_value(&e, b"action");
                        warn_unknown_app_attributes(
                            &mut doc.parse_warnings,
                            &e,
                            &app_id,
                            line,
                            column,
                            offset,
                        );
                        current_app = Some(App {
                            app_id,
                            action,
                            qualifiers: Vec::new(),
                            notes: Vec::new(),
                            location: AppLocation {
                                line,
                                column,
                                byte_offset: offset,
                            },
                            ..Default::default()
                        });
                    }
                    "Qualifier" if in_app => {
                        if let Some(app) = current_app.as_mut() {
                            if let Some(id) = attr_value(&e, b"id").and_then(|s| s.parse().ok()) {
                                app.qualifiers.push(QualifierRef {
                                    qualifier_id: id,
                                    text: None,
                                });
                            }
                        }
                    }
                    "Note" if in_app => {
                        if let Some(app) = current_app.as_mut() {
                            app.notes.push(NoteRef {
                                note_id: attr_value(&e, b"id").and_then(|s| s.parse().ok()),
                                text: None,
                            });
                        }
                    }
                    tag if in_app && is_vehicle_attr(tag) => {
                        if let Some(app) = current_app.as_mut() {
                            if let Some(id) = attr_value(&e, b"id").and_then(|s| s.parse().ok()) {
                                set_vehicle_attr(app, tag, id);
                            }
                        }
                    }
                    "PartType" | "Position" | "BaseVehicle" if in_app => {
                        if let Some(app) = current_app.as_mut() {
                            if let Some(id) = attr_value(&e, b"id").and_then(|s| s.parse().ok()) {
                                match name.as_str() {
                                    "BaseVehicle" => app.base_vehicle_id = Some(id),
                                    "PartType" => app.part_type_id = Some(id),
                                    "Position" => app.position_id = Some(id),
                                    _ => {}
                                }
                            }
                        }
                    }
                    tag if in_app && !is_known_app_element(tag) => {
                        push_warning(
                            &mut doc.parse_warnings,
                            line,
                            column,
                            offset,
                            format!("Unexpected element <{tag}> under <App>"),
                            current_app.as_ref().map(|a| a.app_id.clone()),
                        );
                    }
                    tag if in_header => {
                        if !is_known_header_element(tag) {
                            push_warning(
                                &mut doc.parse_warnings,
                                line,
                                column,
                                offset,
                                format!("Unexpected element <{tag}> under <Header>"),
                                None,
                            );
                        }
                        set_header_field(&mut doc.header, tag, None);
                    }
                    tag if in_footer && tag != "RecordCount" => {
                        push_warning(
                            &mut doc.parse_warnings,
                            line,
                            column,
                            offset,
                            format!("Unexpected element <{tag}> under <Footer>"),
                            None,
                        );
                    }
                    tag if !in_header && !in_app && !in_footer => {
                        push_warning(
                            &mut doc.parse_warnings,
                            line,
                            column,
                            offset,
                            format!("Unexpected top-level element <{tag}> under <ACES>"),
                            None,
                        );
                    }
                    _ => {}
                }
            }
            Event::Empty(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let offset = reader.buffer_position();
                if in_app {
                    if let Some(app) = current_app.as_mut() {
                        match name.as_str() {
                            "Qualifier" => {
                                if let Some(id) = attr_value(&e, b"id").and_then(|s| s.parse().ok())
                                {
                                    app.qualifiers.push(QualifierRef {
                                        qualifier_id: id,
                                        text: None,
                                    });
                                }
                            }
                            "Note" => {
                                app.notes.push(NoteRef {
                                    note_id: attr_value(&e, b"id").and_then(|s| s.parse().ok()),
                                    text: None,
                                });
                            }
                            _ => {
                                if let Some(id) = attr_value(&e, b"id").and_then(|s| s.parse().ok())
                                {
                                    match name.as_str() {
                                        "BaseVehicle" => app.base_vehicle_id = Some(id),
                                        "PartType" => app.part_type_id = Some(id),
                                        "Position" => app.position_id = Some(id),
                                        tag if is_vehicle_attr(tag) => {
                                            set_vehicle_attr(app, tag, id)
                                        }
                                        _ if is_known_app_element(&name) => {}
                                        _ => push_warning(
                                            &mut doc.parse_warnings,
                                            line,
                                            column,
                                            offset,
                                            format!("Unexpected element <{name}> under <App>"),
                                            Some(app.app_id.clone()),
                                        ),
                                    }
                                } else if !is_known_app_element(&name) {
                                    push_warning(
                                        &mut doc.parse_warnings,
                                        line,
                                        column,
                                        offset,
                                        format!("Unexpected element <{name}> under <App>"),
                                        Some(app.app_id.clone()),
                                    );
                                }
                            }
                        }
                    }
                } else if in_header && !is_known_header_element(&name) {
                    push_warning(
                        &mut doc.parse_warnings,
                        line,
                        column,
                        offset,
                        format!("Unexpected element <{name}> under <Header>"),
                        None,
                    );
                }
            }
            Event::Text(t) => {
                let text = t.unescape().unwrap_or_default().into_owned();
                if in_header {
                    set_header_field(&mut doc.header, &current_element, Some(text));
                } else if in_footer && current_element == "RecordCount" {
                    if let Ok(count) = text.trim().parse::<u32>() {
                        doc.footer.record_count = Some(count);
                    } else {
                        push_warning(
                            &mut doc.parse_warnings,
                            line,
                            column,
                            reader.buffer_position(),
                            format!("Footer RecordCount is not a valid integer: '{text}'"),
                            None,
                        );
                    }
                } else if in_app {
                    if let Some(app) = current_app.as_mut() {
                        match current_element.as_str() {
                            "Part" => app.part = Some(text),
                            "BrandLabel" => app.brand_label = Some(text),
                            "BrandAAIAID" => app.brand_aaia_id = Some(text),
                            "Qualifier" => {
                                if let Some(q) = app.qualifiers.last_mut() {
                                    q.text = Some(text);
                                }
                            }
                            "Note" => {
                                if let Some(n) = app.notes.last_mut() {
                                    n.text = Some(text);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match name.as_str() {
                    "Header" => in_header = false,
                    "Footer" => in_footer = false,
                    "App" => {
                        in_app = false;
                        if let Some(app) = current_app.take() {
                            doc.apps.push(app);
                        }
                    }
                    _ => {}
                }
                current_element.clear();
            }
            Event::Eof => break,
            _ => {}
        }

        buf.clear();
    }

    Ok(doc)
}

fn push_warning(
    warnings: &mut Vec<ParseWarning>,
    line: u32,
    column: u32,
    byte_offset: u64,
    message: String,
    app_id: Option<String>,
) {
    warnings.push(ParseWarning {
        line,
        column,
        byte_offset,
        message,
        app_id,
    });
}

fn warn_unknown_app_attributes(
    warnings: &mut Vec<ParseWarning>,
    e: &quick_xml::events::BytesStart<'_>,
    app_id: &str,
    line: u32,
    column: u32,
    byte_offset: u64,
) {
    for attr in e.attributes().flatten() {
        let key = String::from_utf8_lossy(attr.key.as_ref());
        if key != "id" && key != "action" {
            push_warning(
                warnings,
                line,
                column,
                byte_offset,
                format!("Unexpected attribute '{key}' on <App>"),
                Some(app_id.to_string()),
            );
        }
    }
}

fn is_known_app_element(tag: &str) -> bool {
    matches!(
        tag,
        "BaseVehicle"
            | "PartType"
            | "Position"
            | "Part"
            | "BrandLabel"
            | "BrandAAIAID"
            | "Qualifier"
            | "Note"
            | "MfrLabel"
            | "Quantity"
            | "Asset"
            | "Type"
            | "PartTerminology"
            | "DisplayOrder"
            | "MetaData"
    ) || is_vehicle_attr(tag)
}

fn is_known_header_element(tag: &str) -> bool {
    matches!(
        tag,
        "Company"
            | "SenderName"
            | "SenderPhone"
            | "TransferDate"
            | "DocumentTitle"
            | "EffectiveDate"
            | "BrandAAIAID"
            | "ACESVersion"
            | "VcdbVersionDate"
            | "PcdbVersionDate"
            | "QdbVersionDate"
            | "ApprovedFor"
            | "Subscription"
            | "BlankProgram"
            | "MapperVersion"
            | "MapperCompany"
    )
}

fn attr_value(e: &quick_xml::events::BytesStart<'_>, key: &[u8]) -> Option<String> {
    e.attributes()
        .filter_map(|a| a.ok())
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| String::from_utf8(a.value.into_owned()).ok())
}

fn update_position_text(t: &quick_xml::events::BytesText<'_>, line: &mut u32, column: &mut u32) {
    for ch in t.unescape().unwrap_or_default().chars() {
        if ch == '\n' {
            *line += 1;
            *column = 1;
        } else {
            *column += 1;
        }
    }
}

fn is_vehicle_attr(tag: &str) -> bool {
    matches!(
        tag,
        "SubModel"
            | "Region"
            | "EngineBase"
            | "EngineVIN"
            | "EngineDesignation"
            | "EngineVersion"
            | "ValvesPerEngine"
            | "Aspiration"
            | "CylinderHeadType"
            | "FuelType"
            | "Transmission"
            | "TransmissionControlType"
            | "TransmissionNumSpeeds"
            | "BodyType"
            | "BodyNumDoors"
            | "DriveType"
            | "BrakeType"
            | "BrakeSystem"
            | "SteeringType"
            | "SteeringSystem"
            | "BedType"
            | "BedLength"
            | "WheelBase"
            | "FrontBrakeType"
            | "RearBrakeType"
            | "MfrBodyCode"
    )
}

fn set_vehicle_attr(app: &mut App, tag: &str, id: u32) {
    match tag {
        "SubModel" => app.sub_model_id = Some(id),
        "Region" => app.region_id = Some(id),
        "EngineBase" => app.engine_base_id = Some(id),
        "EngineVIN" => app.engine_vin_id = Some(id),
        "EngineDesignation" => app.engine_designation_id = Some(id),
        "EngineVersion" => app.engine_version_id = Some(id),
        "ValvesPerEngine" => app.valves_id = Some(id),
        "Aspiration" => app.aspiration_id = Some(id),
        "CylinderHeadType" => app.cylinder_head_type_id = Some(id),
        "FuelType" => app.fuel_type_id = Some(id),
        "Transmission" => app.transmission_id = Some(id),
        "TransmissionControlType" => app.transmission_control_type_id = Some(id),
        "TransmissionNumSpeeds" => app.transmission_num_speeds_id = Some(id),
        "BodyType" => app.body_type_id = Some(id),
        "BodyNumDoors" => app.body_num_doors_id = Some(id),
        "DriveType" => app.drive_type_id = Some(id),
        "BrakeType" => app.brake_type_id = Some(id),
        "BrakeSystem" => app.brake_system_id = Some(id),
        "SteeringType" => app.steering_type_id = Some(id),
        "SteeringSystem" => app.steering_system_id = Some(id),
        "BedType" => app.bed_type_id = Some(id),
        "BedLength" => app.bed_length_id = Some(id),
        "WheelBase" => app.wheel_base_id = Some(id),
        "FrontBrakeType" => app.front_brake_type_id = Some(id),
        "RearBrakeType" => app.rear_brake_type_id = Some(id),
        "MfrBodyCode" => app.mfr_body_code_id = Some(id),
        _ => {}
    }
}

fn set_header_field(header: &mut Header, element: &str, text: Option<String>) {
    match element {
        "Company" => header.company = text,
        "SenderName" => header.sender_name = text,
        "SenderPhone" => header.sender_phone = text,
        "TransferDate" => header.transfer_date = text,
        "DocumentTitle" => header.document_title = text,
        "EffectiveDate" => header.effective_date = text,
        "BrandAAIAID" => header.brand_aaia_id = text,
        "ACESVersion" => header.aces_version = text,
        "VcdbVersionDate" => header.vcdb_version_date = text,
        "PcdbVersionDate" => header.pcdb_version_date = text,
        "QdbVersionDate" => header.qdb_version_date = text,
        _ => {}
    }
}
