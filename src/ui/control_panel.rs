use crate::core::{ApiCommand, RenameRequest, StartTestRequest, TestConfiguration};
use crate::device;
use crate::session::DeviceSession;

pub(super) fn charge_timeout_rows(ui: &mut egui::Ui, charging: &mut u16, absorption: &mut u16) {
    for (label, minutes) in [
        ("Charging timeout", charging),
        ("Absorption timeout", absorption),
    ] {
        ui.label(label);
        ui.add(
            egui::DragValue::new(minutes)
                .range(0..=device::MAX_CUTOFF_TIME_MIN)
                .suffix(" min"),
        );
        ui.end_row();
    }
}

pub(super) const CHARGE_TIMEOUT_HELP: &str = "0 disables each timeout. Charging time starts when charging becomes active and includes \
     absorption. Absorption time starts when voltage first reaches the target and keeps counting \
     even if voltage drops. The timers overlap; the first to expire stops charging.";

pub(super) fn charge_timeout_summary(charging: u16, absorption: u16) -> String {
    let duration = |minutes: u16| match minutes {
        0 => "disabled".to_owned(),
        _ => format!("{minutes} min"),
    };
    format!(
        "Charging timeout: {} · Absorption timeout: {}",
        duration(charging),
        duration(absorption)
    )
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub(crate) struct ControlPanel {
    selected_device_mode: device::DeviceMode,
    discharge_current: f32,
    discharge_cutoff_voltage: f32,
    discharge_watts: u16,
    discharge_time: u16,
    charge_current: f32,
    charge_voltage: f32,
    charge_cutoff_current: f32,
    charging_timeout_min: u16,
    absorption_timeout_min: u16,
    run_name: String,
    #[serde(skip)]
    discharge_time_enabled: bool,
    #[serde(skip)]
    run_name_edit: String,
    #[serde(skip)]
    synced_run: Option<(String, Option<String>)>,
}

impl Default for ControlPanel {
    fn default() -> Self {
        Self {
            selected_device_mode: device::DeviceMode::DischargeConstantCurrent,
            discharge_current: 0.0,
            discharge_cutoff_voltage: 0.0,
            discharge_watts: 0,
            discharge_time: device::MIN_CUTOFF_TIME_MIN,
            charge_current: 0.0,
            charge_voltage: 0.0,
            charge_cutoff_current: 0.0,
            charging_timeout_min: 0,
            absorption_timeout_min: 0,
            run_name: String::new(),
            discharge_time_enabled: false,
            run_name_edit: String::new(),
            synced_run: None,
        }
    }
}

impl ControlPanel {
    pub(crate) fn ui(&mut self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Control");
        self.settings_ui(ui);
        self.current_run_ui(session, ui);
        self.buttons_ui(session, ui);
    }

    pub(crate) fn ui_mobile_primary(&mut self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        ui.separator();
        ui.heading("Control");
        ui.label(self.selected_device_mode.to_string());
        self.current_run_ui(session, ui);
        ui.scope(|ui| {
            ui.spacing_mut().interact_size = egui::vec2(96.0, 44.0);
            ui.spacing_mut().item_spacing.x = 10.0;
            self.buttons_ui(session, ui);
        });
    }

    pub(crate) fn ui_mobile_settings(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.add_space(10.0);
        egui::CollapsingHeader::new("Test settings")
            .default_open(true)
            .show(ui, |ui| self.settings_ui(ui));
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("control_grid").show(ui, |ui| {
            ui.label("Run name (optional)");
            ui.text_edit_singleline(&mut self.run_name);
            ui.end_row();
            ui.label("Device Mode:");
            egui::ComboBox::from_id_salt("device_mode_selector")
                .selected_text(self.selected_device_mode.to_string())
                .show_ui(ui, |ui| {
                    for mode in [
                        device::DeviceMode::DischargeConstantCurrent,
                        device::DeviceMode::DischargeConstantPower,
                        device::DeviceMode::ChargeConstantVoltage,
                    ] {
                        ui.selectable_value(&mut self.selected_device_mode, mode, mode.to_string());
                    }
                });
            ui.end_row();
            match self.selected_device_mode {
                device::DeviceMode::DischargeConstantCurrent => {
                    self.discharge_constant_current_params(ui);
                }
                device::DeviceMode::DischargeConstantPower => {
                    self.discharge_constant_power_params(ui);
                }
                device::DeviceMode::ChargeConstantVoltage => {
                    self.charge_constant_voltage_params(ui);
                }
            }
        });
        if self.selected_device_mode == device::DeviceMode::ChargeConstantVoltage {
            ui.weak(CHARGE_TIMEOUT_HELP);
        }
    }

    fn current_run_ui(&mut self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        let Some(run_id) = session.current_run.id.clone() else {
            self.synced_run = None;
            self.run_name_edit.clear();
            return;
        };

        if let Some(TestConfiguration::ChargeConstantVoltage {
            charging_timeout_min,
            absorption_timeout_min,
            ..
        }) = session.current_test_config
        {
            ui.label(format!(
                "Current run settings: {}",
                charge_timeout_summary(charging_timeout_min, absorption_timeout_min)
            ));
        }

        if let Some(context) = &session.current_run.cycle {
            self.synced_run = None;
            self.run_name_edit.clear();
            let parent =
                if session.cycle.execution_id.as_deref() == Some(context.execution_id.as_str()) {
                    session
                        .cycle
                        .name
                        .as_deref()
                        .unwrap_or(context.execution_id.as_str())
                } else {
                    context.execution_id.as_str()
                };
            ui.label(format!(
                "Cycle child run {run_id} | Parent: {parent} | Repeat {}, step {}",
                context.repeat_index + 1,
                context.step_index + 1
            ));
            return;
        }

        let authoritative = (run_id.clone(), session.current_run.name.clone());
        if self.synced_run.as_ref() != Some(&authoritative) {
            self.run_name_edit = authoritative.1.clone().unwrap_or_default();
            self.synced_run = Some(authoritative);
        }
        ui.label(format!(
            "Current run: {}",
            session.current_run.name.as_deref().unwrap_or(&run_id)
        ));
        ui.horizontal_wrapped(|ui| {
            ui.label("Edit name");
            ui.text_edit_singleline(&mut self.run_name_edit);
            if ui.button("Rename").clicked() {
                session.rename_current_run(RenameRequest {
                    name: Some(self.run_name_edit.clone()),
                });
            }
        });
    }

    fn buttons_ui(&self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        let selected_mode = self.selected_device_mode;
        match selected_mode {
            device::DeviceMode::DischargeConstantCurrent => {
                self.discharge_constant_current_buttons(session, ui);
            }
            device::DeviceMode::DischargeConstantPower => {
                self.discharge_constant_power_buttons(session, ui);
            }
            device::DeviceMode::ChargeConstantVoltage => {
                self.charge_constant_voltage_buttons(session, ui);
            }
        }
    }

    fn discharge_constant_current_params(&mut self, ui: &mut egui::Ui) {
        ui.label("Discharge Current:");
        ui.add(
            egui::DragValue::new(&mut self.discharge_current)
                .range(
                    device::MIN_DISCHARGE_CURRENT_MA as f32 / 1000.0
                        ..=device::MAX_DISCHARGE_CURRENT_MA as f32 / 1000.0,
                )
                .suffix(" A")
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        ui.label("Cutoff Voltage:");
        ui.add(
            egui::DragValue::new(&mut self.discharge_cutoff_voltage)
                .range(
                    device::MIN_VOLTAGE_MV as f32 / 1000.0..=device::MAX_VOLTAGE_MV as f32 / 1000.0,
                )
                .suffix(" V")
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        ui.checkbox(&mut self.discharge_time_enabled, "Cutoff Time:");
        if self.discharge_time_enabled {
            if self.discharge_time < device::MIN_CUTOFF_TIME_MIN + 1 {
                self.discharge_time = device::MIN_CUTOFF_TIME_MIN + 1;
            }
            ui.add(
                egui::DragValue::new(&mut self.discharge_time)
                    .range(device::MIN_CUTOFF_TIME_MIN + 1..=device::MAX_CUTOFF_TIME_MIN)
                    .suffix(" min")
                    .speed(1.0),
            );
        }
        ui.end_row();
    }

    fn discharge_constant_current_buttons(&self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if session.show_stop_control() {
                if ui
                    .add_enabled(session.can_stop(), egui::Button::new("Stop"))
                    .clicked()
                {
                    session.send_command(ApiCommand::Stop);
                }
            } else if ui
                .add_enabled(session.can_start(), egui::Button::new("Start"))
                .on_disabled_hover_text("Connect the device to a battery first")
                .clicked()
            {
                session.start_test(StartTestRequest {
                    config: TestConfiguration::DischargeConstantCurrent {
                        current_ma: (self.discharge_current * 1000.0) as u16,
                        cutoff_voltage_mv: (self.discharge_cutoff_voltage * 1000.0) as u16,
                        cutoff_time_min: if self.discharge_time_enabled {
                            self.discharge_time
                        } else {
                            device::MIN_CUTOFF_TIME_MIN
                        },
                    },
                    name: Some(self.run_name.clone()),
                });
            }
            if ui
                .add_enabled(session.can_resume(), egui::Button::new("Continue"))
                .clicked()
            {
                session.resume(TestConfiguration::DischargeConstantCurrent {
                    current_ma: (self.discharge_current * 1000.0) as u16,
                    cutoff_voltage_mv: (self.discharge_cutoff_voltage * 1000.0) as u16,
                    cutoff_time_min: if self.discharge_time_enabled {
                        self.discharge_time
                    } else {
                        device::MIN_CUTOFF_TIME_MIN
                    },
                });
            }
            if ui
                .add_enabled(session.can_adjust(), egui::Button::new("Adjust"))
                .clicked()
            {
                session.send_command(ApiCommand::Adjust(
                    TestConfiguration::DischargeConstantCurrent {
                        current_ma: (self.discharge_current * 1000.0) as u16,
                        cutoff_voltage_mv: (self.discharge_cutoff_voltage * 1000.0) as u16,
                        cutoff_time_min: if self.discharge_time_enabled {
                            self.discharge_time
                        } else {
                            device::MIN_CUTOFF_TIME_MIN
                        },
                    },
                ));
            }
        });
    }

    fn discharge_constant_power_params(&mut self, ui: &mut egui::Ui) {
        ui.label("Discharge Power:");
        ui.add(
            egui::DragValue::new(&mut self.discharge_watts)
                .range(device::MIN_POWER_W..=device::MAX_POWER_W)
                .suffix(" W")
                .speed(1.0),
        );
        ui.end_row();
        ui.label("Cutoff Voltage:");
        ui.add(
            egui::DragValue::new(&mut self.discharge_cutoff_voltage)
                .range(
                    device::MIN_VOLTAGE_MV as f32 / 1000.0..=device::MAX_VOLTAGE_MV as f32 / 1000.0,
                )
                .suffix(" V")
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        ui.checkbox(&mut self.discharge_time_enabled, "Cutoff Time:");
        if self.discharge_time_enabled {
            if self.discharge_time < device::MIN_CUTOFF_TIME_MIN + 1 {
                self.discharge_time = device::MIN_CUTOFF_TIME_MIN + 1;
            }
            ui.add(
                egui::DragValue::new(&mut self.discharge_time)
                    .range(device::MIN_CUTOFF_TIME_MIN + 1..=device::MAX_CUTOFF_TIME_MIN)
                    .suffix(" min")
                    .speed(1.0),
            );
        }
        ui.end_row();
    }

    fn discharge_constant_power_buttons(&self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if session.show_stop_control() {
                if ui
                    .add_enabled(session.can_stop(), egui::Button::new("Stop"))
                    .clicked()
                {
                    session.send_command(ApiCommand::Stop);
                }
            } else if ui
                .add_enabled(session.can_start(), egui::Button::new("Start"))
                .on_disabled_hover_text("Connect device to battery first")
                .clicked()
            {
                session.start_test(StartTestRequest {
                    config: TestConfiguration::DischargeConstantPower {
                        power_w: self.discharge_watts,
                        cutoff_voltage_mv: (self.discharge_cutoff_voltage * 1000.0) as u16,
                        cutoff_time_min: if self.discharge_time_enabled {
                            self.discharge_time
                        } else {
                            device::MIN_CUTOFF_TIME_MIN
                        },
                    },
                    name: Some(self.run_name.clone()),
                });
            }
            if ui
                .add_enabled(session.can_resume(), egui::Button::new("Continue"))
                .clicked()
            {
                session.resume(TestConfiguration::DischargeConstantPower {
                    power_w: self.discharge_watts,
                    cutoff_voltage_mv: (self.discharge_cutoff_voltage * 1000.0) as u16,
                    cutoff_time_min: if self.discharge_time_enabled {
                        self.discharge_time
                    } else {
                        device::MIN_CUTOFF_TIME_MIN
                    },
                });
            }
        });
    }

    fn charge_constant_voltage_params(&mut self, ui: &mut egui::Ui) {
        ui.label("Charge Current:");
        ui.add(
            egui::DragValue::new(&mut self.charge_current)
                .suffix(" A")
                .range(
                    device::MIN_CHARGE_CURRENT_MA as f32 / 1000.0
                        ..=device::MAX_CHARGE_CURRENT_MA as f32 / 1000.0,
                )
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        ui.label("Charge Voltage:");
        ui.add(
            egui::DragValue::new(&mut self.charge_voltage)
                .range(
                    device::MIN_VOLTAGE_MV as f32 / 1000.0..=device::MAX_VOLTAGE_MV as f32 / 1000.0,
                )
                .suffix(" V")
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        ui.label("Cutoff Current:");
        ui.add(
            egui::DragValue::new(&mut self.charge_cutoff_current)
                .range(
                    device::MIN_CHARGE_CUTOFF_CURRENT_MA as f32 / 1000.0
                        ..=device::MAX_CHARGE_CUTOFF_CURRENT_MA as f32 / 1000.0,
                )
                .suffix(" A")
                .speed(0.005)
                .max_decimals(2)
                .custom_parser(|s| s.replace(',', ".").parse::<f64>().ok()),
        );
        ui.end_row();
        charge_timeout_rows(
            ui,
            &mut self.charging_timeout_min,
            &mut self.absorption_timeout_min,
        );
    }

    fn charge_config(&self) -> TestConfiguration {
        TestConfiguration::ChargeConstantVoltage {
            current_ma: (self.charge_current * 1000.0) as u16,
            voltage_mv: (self.charge_voltage * 1000.0) as u16,
            cutoff_current_ma: (self.charge_cutoff_current * 1000.0) as u16,
            charging_timeout_min: self.charging_timeout_min,
            absorption_timeout_min: self.absorption_timeout_min,
        }
    }

    fn charge_constant_voltage_buttons(&self, session: &mut DeviceSession, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if session.show_stop_control() {
                if ui
                    .add_enabled(session.can_stop(), egui::Button::new("Stop"))
                    .clicked()
                {
                    session.send_command(ApiCommand::Stop);
                }
            } else if ui
                .add_enabled(session.can_start(), egui::Button::new("Start"))
                .on_disabled_hover_text("Connect device to battery first")
                .clicked()
            {
                session.start_test(StartTestRequest {
                    config: self.charge_config(),
                    name: Some(self.run_name.clone()),
                });
            }
            if ui
                .add_enabled(session.can_resume(), egui::Button::new("Continue"))
                .clicked()
            {
                session.resume(self.charge_config());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_charge_draft_defaults_and_round_trips() -> serde_json::Result<()> {
        let mut panel: ControlPanel = serde_json::from_str(r#"{"charge_current":1.5}"#)?;
        assert!(matches!(
            panel.charge_config(),
            TestConfiguration::ChargeConstantVoltage {
                current_ma: 1500,
                charging_timeout_min: 0,
                absorption_timeout_min: 0,
                ..
            }
        ));
        panel.charging_timeout_min = 999;
        panel.absorption_timeout_min = 30;
        let restored: ControlPanel = serde_json::from_str(&serde_json::to_string(&panel)?)?;
        assert!(matches!(
            restored.charge_config(),
            TestConfiguration::ChargeConstantVoltage {
                charging_timeout_min: 999,
                absorption_timeout_min: 30,
                ..
            }
        ));
        Ok(())
    }
}
