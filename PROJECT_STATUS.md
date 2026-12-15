# FAS 14: Direktmontering i rackvyn

- Tomma U-platser har en klickbar `[ Montera enhet ]`-knapp och genvägen `M`.
- Place Mode visar lösa servrar och switchar, placeringsvalidering, status samt `[ Place out ]`/`[ Cancel ]`.
- U-markören flyttar förhandsvisningen; mus, mushjul och tangentbord stöder val av enhet och rackposition.
- Blinkande giltig/ogiltig förhandsvisning täcker enhetens U-höjd. Montering använder världens befintliga mount-flöde och stannar i Place Mode för batchmontering.

# Projektstatus

## FAS 13: Fri rackplacering

- Rack-plot-modellen borttagen; rack placeras med `P` på valfri tom `Tile::Floor`.
- `U` återställer platsen till vanlig golvruta och returnerar racket till inventariet.
- Gångbarhet och situationspanel uppdaterade; väggar, rack, kylenheter och kund-demarc blockerar placering.
- Äldre sparfiler där plattan serialiserats som `RackPad` laddas som `Tile::Floor`.
- Tester täcker placering utan fritt utrymme runt racket, blockerade rutor och äldre sparfil.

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
- `cargo test`: 94 tester godkända
- `cargo check`: godkänd
