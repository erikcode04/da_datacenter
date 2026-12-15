# Projektstatus

## FAS 12: Kund-Demarc och kontrakt

- Kund-demarc på `(1, 4)` implementerad som `Tile::CustomerDemarc`.
- Kundport `cust0` med stabilt port-ID, SFP28-transceiver och VLAN 10.
- Kundkontrakt, kontraktstatus, tilldelad server och ekonomi tillagd i `WorldState`.
- Tick-logiken uppdaterar SLA, serverlast, intäkter och elkostnad.
- Golvstatus, `customer_view.rs`, serverval och portpanel integrerad i appen.
- Kabelavstånd använder kundens golvposition; DAC nekas mellan kunddemarc och rack.
- Omfattande save/load-fält har serde-default för äldre sparfiler.

## Verifiering

- `cargo fmt --check`: godkänd
- `cargo test`: 89 tester godkända
- `cargo check`: godkänd
