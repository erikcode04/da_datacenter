use crate::sim::{CableType, InventoryItemKind};
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

const ESD: [&str; 16] = [
    "................",
    "....kkkkkk......",
    "...kbbbbbbk.....",
    "..kbbssssbbk....",
    "..kbswwwwsbk....",
    "..kbbssssbbk....",
    "...kbbbbbbk.....",
    "....kkkkbbk.....",
    ".......kbbk.....",
    "......kbbk......",
    ".....kbbk..kkk..",
    ".....kbbk.ksssk.",
    "......kbbkssgsk.",
    ".......kk.ksssk.",
    "...........kkk..",
    "................",
];
const POWER_METER: [&str; 16] = [
    "......kkkk......",
    ".....kddddk.....",
    "....kyyyyyyk....",
    "....kykkkkky....",
    "....kykcccky....",
    "....kykcccky....",
    "....kykkkkky....",
    "....kyyyyyyk....",
    "....kybkybky....",
    "....kyyyyyyk....",
    "....kybkybky....",
    "....kyyyyyyk....",
    ".....kyyyyk.....",
    "......kkkk......",
    "................",
    "................",
];
const CLEANER: [&str; 16] = [
    "................",
    "...........kkk..",
    "..........kccck.",
    ".........kccccck",
    "........kccwwwck",
    ".......kccwwwck.",
    "......kccwwwck..",
    ".....kccwwwck...",
    "....kccwwwck....",
    "...kdddddk......",
    "..kssssk........",
    ".ksskk..........",
    "kwk.............",
    "kk..............",
    "................",
    "................",
];
const SERVER: [&str; 16] = [
    "................",
    "................",
    "....kkkkkkkkkk..",
    "...kssssssssssk.",
    "..kssssssssssssk",
    ".kkkkkkkkkkkkkkk",
    ".kddkddkddkddkdk",
    ".kddkddkddkddklk",
    ".kddkddkddkddkrk",
    ".kkkkkkkkkkkkkkk",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const SWITCH: [&str; 16] = [
    "................",
    "................",
    "....kkkkkkkkkk..",
    "...kddddddddddk.",
    "..kddddddddddddk",
    ".kkkkkkkkkkkkkkk",
    ".kdldldldldkccdk",
    ".kdddddddddkdddk",
    ".kdldldldldkccdk",
    ".kkkkkkkkkkkkkkk",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const BLANKING_PANEL: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    ".kkkkkkkkkkkkkk.",
    ".kddddddddddddk.",
    ".kdsdskggksdsdk.",
    ".kddddddddddddk.",
    ".kkkkkkkkkkkkkk.",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const RAM: [&str; 16] = [
    "................",
    "..........kkkk..",
    ".........keeeek.",
    "........keekkek.",
    ".......keekkek..",
    "......keeeekg...",
    ".....keekkeg....",
    "....keekkeg.....",
    "...keeeekg......",
    "..keekkeg.......",
    ".keekkeg........",
    "keeeekg.........",
    "kggggk..........",
    ".kkkk...........",
    "................",
    "................",
];
const DRIVE: [&str; 16] = [
    "................",
    "................",
    ".....kkkkkkkk...",
    "....kssssssssk..",
    "...ksswwwwssssk.",
    "..kssssssssssssk",
    ".kdddddddddddddk",
    ".kddssssssssdddk",
    ".kddssssssssdldk",
    ".kdddddddddddddk",
    "..kkkkkkkkkkkkk.",
    "................",
    "................",
    "................",
    "................",
    "................",
];
const FAN: [&str; 16] = [
    "................",
    ".....kkkkkk.....",
    "....kllllllk....",
    "...kddddddddk...",
    "...kdkkkkkkdk...",
    "...kdkdssdkdk...",
    "...kdkssddkdk...",
    "...kdkddddkdk...",
    "...kdkddsskdk...",
    "...kdkdssdkdk...",
    "...kdkkkkkkdk...",
    "...kddddddddk...",
    "....kkkkkkkk....",
    "................",
    "................",
    "................",
];
const TRANSCEIVER: [&str; 16] = [
    "................",
    ".........kkkk...",
    "........kggggk..",
    ".......kssssggk.",
    "......kssssssgk.",
    ".....kssssssssk.",
    "....kssssssssk..",
    "...kbbbbssssk...",
    "..kbbbbbbssk....",
    "..kbkkkkbbsk....",
    "..kbkkkkbsk.....",
    "..kbbbbkk.......",
    "...kkkk.........",
    "................",
    "................",
    "................",
];
const CABLE: [&str; 16] = [
    "................",
    ".....kkkkkk.....",
    "...kkXXXXXXkk...",
    "..kXXkkkkkkXXk..",
    ".kXXk......kXXk.",
    ".kXXk......kXXk.",
    ".kXXk......kXXk.",
    "..kXXkkkkkkXXk..",
    "...kkXXXXXXkk...",
    "....kXXkkXXk....",
    "...kPPk..kPPk...",
    "..kPPPk..kPPPk..",
    "..kPPk....kPPk..",
    "...kk......kk...",
    "................",
    "................",
];

pub struct ItemSprite {
    rows: &'static [&'static str; 16],
    cable: Option<CableType>,
}

const EMPTY_SLOT: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "..dddddddddddd..",
    "..dkkkkkkkkkkd..",
    "..dk.kk.kk.kkd..",
    "..dkkkkkkkkkkd..",
    "..dkkkkkkkkkkd..",
    "..dk.kk.kk.kkd..",
    "..dkkkkkkkkkkd..",
    "..dddddddddddd..",
    "................",
    "................",
    "................",
    "................",
];

pub fn empty_slot_sprite() -> ItemSprite {
    ItemSprite {
        rows: &EMPTY_SLOT,
        cable: None,
    }
}

pub fn sprite_for_item(kind: InventoryItemKind) -> ItemSprite {
    let rows = match kind {
        InventoryItemKind::EsdWristStrap => &ESD,
        InventoryItemKind::OpticalPowerMeter => &POWER_METER,
        InventoryItemKind::OneClickCleaner => &CLEANER,
        InventoryItemKind::LooseServer => &SERVER,
        InventoryItemKind::LooseSwitch => &SWITCH,
        InventoryItemKind::RackCabinet => &SERVER,
        InventoryItemKind::BlankingPanel => &BLANKING_PANEL,
        InventoryItemKind::Ram => &RAM,
        InventoryItemKind::Drive => &DRIVE,
        InventoryItemKind::Fan => &FAN,
        InventoryItemKind::Transceiver => &TRANSCEIVER,
        InventoryItemKind::Cable(_) => &CABLE,
    };
    ItemSprite {
        rows,
        cable: match kind {
            InventoryItemKind::Cable(cable) => Some(cable),
            _ => None,
        },
    }
}

fn palette_color(ch: u8) -> Option<Color> {
    match ch {
        b'.' => None,
        b'k' => Some(Color::Rgb(16, 18, 24)),
        b'w' => Some(Color::Rgb(235, 240, 248)),
        b's' => Some(Color::Rgb(168, 178, 192)),
        b'd' => Some(Color::Rgb(88, 96, 112)),
        b'g' => Some(Color::Rgb(235, 190, 55)),
        b'y' => Some(Color::Rgb(245, 210, 48)),
        b'b' => Some(Color::Rgb(55, 130, 230)),
        b'c' => Some(Color::Rgb(56, 215, 225)),
        b'm' => Some(Color::Rgb(225, 85, 165)),
        b'e' => Some(Color::Rgb(55, 165, 85)),
        b'l' => Some(Color::Rgb(80, 235, 120)),
        b'r' => Some(Color::Rgb(225, 65, 65)),
        _ => panic!("Okänd pixelfärg: {}", char::from(ch)),
    }
}

pub fn render_sprite_lines(sprite: &ItemSprite, background: Color) -> Vec<Line<'static>> {
    let color = |ch, row, col| {
        let ch = match (ch, sprite.cable) {
            (b'X', Some(cable)) => match cable {
                CableType::Cat6A => b'b',
                CableType::DacTwinax => b'd',
                CableType::MmfOm4 => b'c',
                CableType::SmfOs2 => b'y',
                CableType::MpoTrunk => b'm',
            },
            (b'P', Some(cable)) => match cable {
                CableType::Cat6A if row == 12 && (col == 4 || col == 11) => b'g',
                CableType::Cat6A | CableType::DacTwinax => b's',
                CableType::MmfOm4 => b'w',
                CableType::SmfOs2 => b'b',
                CableType::MpoTrunk => b'd',
            },
            _ => ch,
        };
        palette_color(ch).unwrap_or(background)
    };
    (0..8)
        .map(|pair| {
            let top = sprite.rows[pair * 2].as_bytes();
            let bottom = sprite.rows[pair * 2 + 1].as_bytes();
            Line::from(
                (0..16)
                    .map(|col| {
                        Span::styled(
                            "▀",
                            Style::default()
                                .fg(color(top[col], pair * 2, col))
                                .bg(color(bottom[col], pair * 2 + 1, col)),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_item_sprites_have_valid_dimensions_and_colors() {
        let kinds = [
            InventoryItemKind::EsdWristStrap,
            InventoryItemKind::OpticalPowerMeter,
            InventoryItemKind::OneClickCleaner,
            InventoryItemKind::LooseServer,
            InventoryItemKind::LooseSwitch,
            InventoryItemKind::BlankingPanel,
            InventoryItemKind::Ram,
            InventoryItemKind::Drive,
            InventoryItemKind::Fan,
            InventoryItemKind::Transceiver,
            InventoryItemKind::Cable(CableType::Cat6A),
            InventoryItemKind::Cable(CableType::DacTwinax),
            InventoryItemKind::Cable(CableType::MmfOm4),
            InventoryItemKind::Cable(CableType::SmfOs2),
            InventoryItemKind::Cable(CableType::MpoTrunk),
        ];
        for kind in kinds {
            let sprite = sprite_for_item(kind);
            assert!(sprite.rows.iter().all(|row| row.len() == 16), "{kind:?}");
            let lines = render_sprite_lines(&sprite, Color::Black);
            assert_eq!(lines.len(), 8, "{kind:?}");
            assert!(lines.iter().all(|line| line.spans.len() == 16), "{kind:?}");
        }
    }

    #[test]
    fn cable_types_have_distinct_wire_and_connector_colors() {
        let render = |kind| {
            render_sprite_lines(
                &sprite_for_item(InventoryItemKind::Cable(kind)),
                Color::Black,
            )
        };
        let cables = [
            CableType::Cat6A,
            CableType::DacTwinax,
            CableType::MmfOm4,
            CableType::SmfOs2,
            CableType::MpoTrunk,
        ];
        let colors: Vec<_> = cables
            .into_iter()
            .map(|cable| {
                let lines = render(cable);
                (lines[1].spans[5].style.fg, lines[5].spans[4].style.fg)
            })
            .collect();
        for (index, color) in colors.iter().enumerate() {
            assert!(!colors[..index].contains(color));
        }
    }
}
