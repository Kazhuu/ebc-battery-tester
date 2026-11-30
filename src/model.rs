//! ZKETECH tester model table.
//!
//! All EBC/EBD testers speak the same frame protocol. They differ only in the
//! model code sent in every inbound frame (byte 15 of the payload) and in
//! their electrical limits. Some models share a code and can only be told
//! apart by firmware version, which is only present in firmware report frames.

/// Electrical limits of a tester model, in the units used by the commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelLimits {
    pub(crate) max_discharge_current_ma: u16,
    pub(crate) max_charge_current_ma: u16,
    pub(crate) max_cutoff_voltage_mv: u16,
    pub(crate) max_charge_voltage_mv: u16,
    pub(crate) max_power_w: u16,
}

/// Limits used for the EBC-A20 and for every model without its own entry.
/// These are the limits the application used before model detection existed.
pub(crate) const DEFAULT_LIMITS: ModelLimits = ModelLimits {
    max_discharge_current_ma: 20000,
    max_charge_current_ma: 5000,
    max_cutoff_voltage_mv: 30000,
    max_charge_voltage_mv: 30000,
    max_power_w: 999,
};

const A40L_LIMITS: ModelLimits = ModelLimits {
    max_discharge_current_ma: 40000,
    max_charge_current_ma: 40000,
    max_cutoff_voltage_mv: 5000,
    max_charge_voltage_mv: 5000,
    max_power_w: 200,
};

const A50L_LIMITS: ModelLimits = ModelLimits {
    max_discharge_current_ma: 50000,
    max_charge_current_ma: 50000,
    max_cutoff_voltage_mv: 5000,
    max_charge_voltage_mv: 5000,
    max_power_w: 250,
};

#[derive(Debug)]
pub(crate) struct ModelDefinition {
    pub(crate) name: &'static str,
    code: u8,
    // `Some` if this entry only matches one firmware version. An entry with
    // `None` is the fallback for its code.
    version: Option<u16>,
    limits: Option<ModelLimits>,
}

impl ModelDefinition {
    pub(crate) fn limits(&self) -> ModelLimits {
        self.limits.unwrap_or(DEFAULT_LIMITS)
    }
}

const fn model(
    name: &'static str,
    code: u8,
    version: Option<u16>,
    limits: Option<ModelLimits>,
) -> ModelDefinition {
    ModelDefinition {
        name,
        code,
        version,
        limits,
    }
}

// Version numbers are the raw value sent by the device, e.g. 311 = 3.1.1.
static MODELS: &[ModelDefinition] = &[
    model("EBC-A05+", 5, Some(302), None),
    model("EBC-A05", 5, None, None),
    model("EBC-A10+", 6, Some(310), None),
    model("EBC-A10H", 6, None, None),
    model("EBC-A20+", 9, Some(311), None),
    model("EBC-A20", 9, None, None),
    model("EBC-A50L", 10, Some(311), Some(A50L_LIMITS)),
    model("EBC-A40L", 10, None, Some(A40L_LIMITS)),
    model("EBD-M10", 20, Some(310), None),
    model("EBD-A10H", 20, None, None),
    model("EBD-M03+", 25, Some(310), None),
    model("EBD-M05", 25, Some(315), None),
    model("EBD-M03", 25, None, None),
    model("EBD-A100L", 38, Some(310), None),
    model("EBC-A100L", 38, Some(311), None),
    model("EBD-A100", 38, None, None),
];

/// Result of resolving a model code (and, if known, a firmware version).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Detection {
    Known(&'static ModelDefinition),
    /// The code is shared by models that differ in their limits, and no
    /// firmware report has been received yet.
    VersionPending(u8),
    Unknown(u8),
}

impl Detection {
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Known(model) => model.name.to_owned(),
            Self::VersionPending(10) => "EBC-A40L/A50L".to_owned(),
            Self::VersionPending(code) | Self::Unknown(code) => {
                format!("Unknown ({code:#04x})")
            }
        }
    }

    pub(crate) fn limits(&self) -> ModelLimits {
        match self {
            Self::Known(model) => model.limits(),
            // Until the version is known, use the smaller of both models.
            Self::VersionPending(10) => A40L_LIMITS,
            Self::VersionPending(_) | Self::Unknown(_) => DEFAULT_LIMITS,
        }
    }
}

/// Resolves the raw model code sent by the device. Some devices add 100 to
/// the code, so only the remainder identifies the model.
pub(crate) fn detect(raw_code: u8, version: Option<u16>) -> Detection {
    let code = raw_code % 100;
    let mut fallback = None;
    for model in MODELS.iter().filter(|m| m.code == code) {
        match model.version {
            None => fallback = Some(model),
            Some(v) if version == Some(v) => return Detection::Known(model),
            Some(_) => {}
        }
    }
    // A40L and A50L have different limits, so wait for the version.
    if code == 10 && version.is_none() {
        return Detection::VersionPending(code);
    }
    match fallback {
        Some(model) => Detection::Known(model),
        None => Detection::Unknown(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a20_with_and_without_offset() {
        assert_eq!(detect(9, None).name(), "EBC-A20");
        assert_eq!(detect(109, Some(302)).name(), "EBC-A20");
        assert_eq!(detect(9, None).limits(), DEFAULT_LIMITS);
    }

    #[test]
    fn a40l_and_a50l_by_version() {
        assert!(matches!(detect(10, None), Detection::VersionPending(10)));
        assert_eq!(detect(10, None).limits(), A40L_LIMITS);
        assert_eq!(detect(110, Some(302)).name(), "EBC-A40L");
        assert_eq!(detect(10, Some(311)).name(), "EBC-A50L");
        assert_eq!(detect(10, Some(311)).limits(), A50L_LIMITS);
    }

    #[test]
    fn unknown_code() {
        assert_eq!(detect(42, None).name(), "Unknown (0x2a)");
        assert_eq!(detect(42, None).limits(), DEFAULT_LIMITS);
    }
}
