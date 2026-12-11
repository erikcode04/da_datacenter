# DWARF-RACK - aktuell projektstatus

## Översikt

DWARF-RACK är ett terminalbaserat datacenter-simulatorspel skrivet i Rust.
Projektet använder `ratatui` för gränssnittet och `crossterm` för terminalhantering.

Den nuvarande versionen är en första MVP-grund med ett navigerbart datacentergolv
och en rack-dashboard. Telemetrin och händelseloggen använder statiska exempeldata.

## Teknisk setup

- Språk: Rust, edition 2024
- TUI: `ratatui`
- Terminalinput och terminalhantering: `crossterm`
- Serialisering: `serde`
- Förberedda beroenden:
  - `serde_json`
  - `directories`
  - `slotmap`
  - `anyhow`
  - `thiserror`

Manifestet finns i `Cargo.toml` och låsta beroendeversioner i `Cargo.lock`.

## Projektstruktur

```text
dwarf-rack/
├── Cargo.toml
├── Cargo.lock
├── PROJECT_STATUS.md
├── .gitignore
└── src/
    ├── main.rs
    ├── app.rs
    ├── sim/
    │   ├── mod.rs
    │   ├── floor.rs
    │   ├── world.rs
    │   ├── network.rs
    │   ├── cables.rs
    │   └── thermal.rs
    └── ui/
        ├── mod.rs
        ├── floor_view.rs
        ├── layout.rs
        ├── rack_view.rs
        └── telemetry.rs
```

## Implementerat

### Terminalprogram

`main.rs` innehåller:

- Initiering av raw mode
- Växling till alternativ terminalskärm
- Ratatui-terminal
- Händelsepollning
- Tangentbordsstyrning
- Återställning av terminalen när programmet avslutas

### UI-state

`app.rs` innehåller `AppState`, som håller temporärt gränssnittstillstånd.
Det håller aktivt spelläge, valt rack och valt nodindex vid inspektion.

### Simuleringsmodell

`sim/` är separerad från UI-lagret och innehåller inga beroenden på Ratatui
eller Crossterm.

Modellen innehåller:

- `WorldState`
- `FloorMap`, `Tile`, `PlayerState` och `Direction`
- `Rack`
- `ServerNode`
- `NetworkPort`
- `PortState`
- `Cable`
- `ThermalGrid`
- Typade ID:n:
  - `RackId`
  - `NodeId`
  - `CableId`

Simuleringsobjekten kan serialiseras med Serde.

### Dashboard

`ui/` innehåller:

- Layout med rackvy och telemetripanel
- Golvvy med 8×8 RGB-pixelsprites (8×4 terminaltecken), riktning, mjuk kamera och situationspanel
- Statusfärger för rack och förhandsvisning av rack eller CRAC framför spelaren
- Statisk rackvisualisering
- Nodmarkering
- CPU-, minnes- och temperaturmätare
- Nätverkstrafikpanel
- Kernel/IPMI-händelselogg

Dashboarden använder exempeldata från `WorldState::demo()`.
Spelet startar på en 20×12-karta med tre rack och två kylenheter.
Golvyn använder half-block-tecken och RGB-färger; en terminal med stöd för
truecolor rekommenderas. Rackens ljusdioder och CRAC-enheternas visuella
kalluftsmarkeringar animeras, men kylningen simuleras inte.
Golvyn visar rackens nodstatus och temperatur från exempeldata. Gul rackfärg
betyder minst en avstängd nod, röd betyder minst en nod på 80 °C eller mer,
och ett tomt rack visas grått. Rumstemperatur, effekt och PUE visas som
ej simulerade; CRAC-enheter kan ännu inte inspekteras.
Spelaren kan inte gå genom väggar, rack eller kylenheter. Senaste riktningen
sparas även när rörelsen blockeras. Golvkartan och spelarens position kan
serialiseras, men save/load är ännu inte implementerat.

## Köra projektet

Kör från projektmappen:

```powershell
cd C:\Users\Erik\Desktop\datacenterlife\dwarf-rack
cargo run
```

Om `cargo` inte finns på PATH:

```powershell
cd C:\Users\Erik\Desktop\datacenterlife\dwarf-rack
C:\Users\Erik\.cargo\bin\cargo.exe run
```

### Tangentbordskontroller

- Golvläge: `WASD` eller piltangenterna flyttar; `E` inspekterar racket framför spelaren.
- Rackläge: `↑` / `↓` eller `k` / `j` väljer nod; `Space` slår på/av vald nod.
- Rackläge: `Esc`, `E` eller `Backspace` återgår till golvet.
- `Q` avslutar i båda lägena.

## Verifiering

Följande kommandon har körts utan kompileringsfel:

```powershell
cargo fmt --check
cargo test
cargo check
```

Automatiserade tester täcker bland annat förflyttning, lägesbyte, rackval,
serialisering och rendering.

## Inte implementerat ännu

Följande delar från arkitekturen återstår:

- Simuleringens `tick()`-loop
- Automatisk förändring av strömförbrukning
- Värmeberäkning från effektförbrukning
- CRAC- och airflow-simulering
- Spine-leaf-nätverk och routing
- Kabelvalidering, längdgränser och tray congestion
- Save/load till disk
- Domänfel med `thiserror`
- IPMI-händelser som skapas dynamiskt av simuleringen
- Trait-baserade hårdvaruegenskaper
- Dynamisk telemetri som förändras över tid

## Rekommenderad nästa utvecklingsordning

1. Implementera `WorldState::tick()`.
2. Lägg till effektförbrukning och värmegenerering för servrar.
3. Implementera dynamisk telemetri och händelselogg.
4. Lägg till save/load med `serde_json` och `directories`.
5. Bygg därefter nätverks-, kabel- och kylsimuleringen stegvis.
