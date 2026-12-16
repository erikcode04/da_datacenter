use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    network::{FiberMode, LinkError, NetworkPort, PortFormFactor, PortId},
    world::CableId,
};

pub const DIRTY_FIBER_THRESHOLD: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CableType {
    Cat6A,
    DacTwinax,
    MmfOm4,
    SmfOs2,
    MpoTrunk,
}

impl CableType {
    pub fn next(self) -> Self {
        match self {
            Self::Cat6A => Self::DacTwinax,
            Self::DacTwinax => Self::MmfOm4,
            Self::MmfOm4 => Self::SmfOs2,
            Self::SmfOs2 => Self::MpoTrunk,
            Self::MpoTrunk => Self::Cat6A,
        }
    }

    pub fn connector(self) -> ConnectorType {
        match self {
            Self::Cat6A => ConnectorType::Rj45,
            Self::DacTwinax => ConnectorType::FixedSfp,
            Self::MmfOm4 | Self::SmfOs2 => ConnectorType::LcDuplex,
            Self::MpoTrunk => ConnectorType::Mpo12,
        }
    }

    pub fn is_fiber(self) -> bool {
        matches!(self, Self::MmfOm4 | Self::SmfOs2 | Self::MpoTrunk)
    }

    pub fn max_length(self) -> f32 {
        match self {
            Self::Cat6A | Self::MmfOm4 | Self::MpoTrunk => 100.0,
            Self::DacTwinax => 5.0,
            Self::SmfOs2 => 10_000.0,
        }
    }
}

impl std::fmt::Display for CableType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cat6A => "Cat6A",
            Self::DacTwinax => "DAC",
            Self::MmfOm4 => "MMF OM4",
            Self::SmfOs2 => "SMF OS2",
            Self::MpoTrunk => "MPO trunk",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorType {
    Rj45,
    LcDuplex,
    Mpo12,
    FixedSfp,
}

impl ConnectorType {
    pub fn fits(self, form_factor: PortFormFactor) -> bool {
        match self {
            Self::Rj45 => form_factor == PortFormFactor::Rj45,
            Self::FixedSfp => form_factor == PortFormFactor::Sfp28,
            Self::LcDuplex => matches!(
                form_factor,
                PortFormFactor::Sfp28 | PortFormFactor::Qsfp28 | PortFormFactor::QsfpDd
            ),
            Self::Mpo12 => matches!(form_factor, PortFormFactor::Qsfp28 | PortFormFactor::QsfpDd),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cable {
    pub id: CableId,
    pub cable_type: CableType,
    pub connector: ConnectorType,
    pub length_meters: f32,
    pub end_a: PortId,
    pub end_b: PortId,
    pub contamination: f32,
    pub is_neatly_routed: bool,
}

#[derive(Debug, Error, PartialEq)]
pub enum CableError {
    #[error("porten finns inte")]
    PortNotFound,
    #[error("porten är redan ansluten")]
    PortOccupied,
    #[error("en kabel måste ansluta två olika portar")]
    SamePort,
    #[error("servern saknar rackposition på golvkartan")]
    MissingLocation,
    #[error("DAC får bara dras inom samma rack")]
    DacBetweenRacks,
    #[error("kabellängden {actual:.2} m överskrider max {max:.2} m")]
    TooLong { actual: f32, max: f32 },
    #[error("kabellängden måste vara ett ändligt, icke-negativt tal")]
    InvalidLength,
    #[error("kabeltyp och kontakt passar inte ihop")]
    WrongConnector,
    #[error("kontakten passar inte portens formfaktor")]
    IncompatiblePort,
    #[error("porten har ingen kabel")]
    NoCable,
    #[error("kabeln är inte en fiberkabel")]
    NotFiber,
    #[error("inga fiberrengörare kvar")]
    NoCleaner,
    #[error("optisk effektmätare saknas")]
    NoOpticalMeter,
    #[error("optisk signal saknas eller kan inte mätas")]
    NoOpticalSignal,
    #[error("reservkabel av vald typ saknas")]
    NoSpareCable,
    #[error("reservkabelns kontaminering är ogiltig")]
    InvalidContamination,
    #[error("kabelns motpart eller referens saknas")]
    BrokenConnection,
    #[error("kabel-ID kan inte tilldelas")]
    IdExhausted,
    #[error("topologin tillåter inte denna anslutning")]
    InvalidTopology,
    #[error("{0}")]
    LinkMismatch(#[from] LinkError),
}

pub fn validate_connection(
    cable_type: CableType,
    connector: ConnectorType,
    length_meters: f32,
    same_rack: bool,
    a: &NetworkPort,
    b: &NetworkPort,
) -> Result<(), CableError> {
    if cable_type.connector() != connector {
        return Err(CableError::WrongConnector);
    }
    if cable_type == CableType::DacTwinax && !same_rack {
        return Err(CableError::DacBetweenRacks);
    }
    if !length_meters.is_finite() || length_meters < 0.0 {
        return Err(CableError::InvalidLength);
    }
    if length_meters > cable_type.max_length() {
        return Err(CableError::TooLong {
            actual: length_meters,
            max: cable_type.max_length(),
        });
    }
    if !connector.fits(a.form_factor) || !connector.fits(b.form_factor) {
        return Err(CableError::IncompatiblePort);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DeviceId, PortKind, world::NodeId};

    fn port(id: usize, form: PortFormFactor) -> NetworkPort {
        NetworkPort::demo(
            PortId {
                owner: DeviceId::Server(NodeId(id)),
                kind: PortKind::Nic(0),
            },
            "eth0",
            form,
        )
    }

    #[test]
    fn validates_exact_length_limits_connectors_and_racks() {
        let a = port(0, PortFormFactor::Sfp28);
        let b = port(1, PortFormFactor::Sfp28);
        assert!(
            validate_connection(
                CableType::DacTwinax,
                ConnectorType::FixedSfp,
                5.0,
                true,
                &a,
                &b
            )
            .is_ok()
        );
        assert!(matches!(
            validate_connection(
                CableType::DacTwinax,
                ConnectorType::FixedSfp,
                5.01,
                true,
                &a,
                &b
            ),
            Err(CableError::TooLong { .. })
        ));
        assert_eq!(
            validate_connection(
                CableType::DacTwinax,
                ConnectorType::FixedSfp,
                1.0,
                false,
                &a,
                &b
            ),
            Err(CableError::DacBetweenRacks)
        );
        assert_eq!(
            validate_connection(CableType::MmfOm4, ConnectorType::Rj45, 1.0, true, &a, &b),
            Err(CableError::WrongConnector)
        );
        assert!(
            validate_connection(
                CableType::MmfOm4,
                ConnectorType::LcDuplex,
                100.0,
                true,
                &a,
                &b
            )
            .is_ok()
        );
        assert!(matches!(
            validate_connection(
                CableType::MmfOm4,
                ConnectorType::LcDuplex,
                100.01,
                true,
                &a,
                &b
            ),
            Err(CableError::TooLong { .. })
        ));
        assert!(matches!(
            validate_connection(
                CableType::MmfOm4,
                ConnectorType::LcDuplex,
                f32::NAN,
                true,
                &a,
                &b
            ),
            Err(CableError::InvalidLength)
        ));
        let rj = port(2, PortFormFactor::Rj45);
        assert!(
            validate_connection(
                CableType::Cat6A,
                ConnectorType::Rj45,
                100.0,
                false,
                &rj,
                &rj
            )
            .is_ok()
        );
        assert!(matches!(
            validate_connection(
                CableType::Cat6A,
                ConnectorType::Rj45,
                100.01,
                false,
                &rj,
                &rj
            ),
            Err(CableError::TooLong { .. })
        ));
        assert_eq!(
            validate_connection(CableType::Cat6A, ConnectorType::Rj45, 1.0, true, &a, &b),
            Err(CableError::IncompatiblePort)
        );
    }
}

pub fn link_compatibility(
    cable: &Cable,
    a: &NetworkPort,
    b: &NetworkPort,
) -> Result<u32, LinkError> {
    cable_type_compatibility(cable.cable_type, a, b)
}

pub fn cable_type_compatibility(
    cable_type: CableType,
    a: &NetworkPort,
    b: &NetworkPort,
) -> Result<u32, LinkError> {
    if a.form_factor != b.form_factor {
        return Err(LinkError::PortMismatch);
    }
    match cable_type {
        CableType::Cat6A => Ok(10),
        CableType::DacTwinax => Ok(25),
        CableType::MmfOm4 | CableType::SmfOs2 | CableType::MpoTrunk => {
            let a = a
                .transceiver
                .as_ref()
                .ok_or(LinkError::MissingTransceiver)?;
            let b = b
                .transceiver
                .as_ref()
                .ok_or(LinkError::MissingTransceiver)?;
            let media = if cable_type == CableType::SmfOs2 {
                FiberMode::SingleMode
            } else {
                FiberMode::MultiMode
            };
            if a.media_support != media || b.media_support != media {
                return Err(LinkError::MediaMismatch);
            }
            if a.wavelength_nm != b.wavelength_nm
                || a.speed_gbps == 0
                || a.speed_gbps != b.speed_gbps
            {
                return Err(LinkError::OpticsMismatch);
            }
            Ok(a.speed_gbps)
        }
    }
}
