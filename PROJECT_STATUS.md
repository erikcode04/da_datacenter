# DWARF-RACK - aktuell projektstatus

## Översikt

DWARF-RACK är ett terminalbaserat datacenter-simulatorspel skrivet i Rust.
Projektet använder `ratatui` för gränssnittet och `crossterm` för terminalhantering.

Den nuvarande versionen har ett navigerbart datacentergolv, rack-, nätverks-,
underhålls- och kylpaneler samt förenklad simulering av serverlast, ström och
temperatur. MVP-faserna 1–7 är implementerade inom de förenklingar som anges
nedan; övriga delar av den större arkitekturen återstår.

## Teknisk setup

- Språk: Rust, edition 2024
- TUI: `ratatui`
- Terminalinput och terminalhantering: `crossterm`
- Serialisering: `serde`
- Spelfiler: `serde_json`, `directories`
- Felhantering: `anyhow`, `thiserror`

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
    │   ├── maintenance.rs
    │   ├── persistence.rs
    │   ├── world.rs
    │   ├── network.rs
    │   ├── cables.rs
    │   └── thermal.rs
    └── ui/
        ├── mod.rs
        ├── cooling_view.rs
        ├── floor_view.rs
        ├── inventory_view.rs
        ├── item_sprites.rs
        ├── layout.rs
        ├── network_view.rs
        ├── rack_view.rs
        ├── repair_view.rs
        ├── server_view.rs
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
- Musfångst och vänsterklick för servervyn samt mushovring i inventory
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
- `RackSlot`, `DeviceId` och dubbla PDU-matningar
- `ServerNode`
- Strömtillstånd, komponenter, PSU:er och BMC med SEL-händelser
- `NetworkPort`
- `PortId`, `PortFormFactor`, `Transceiver`, `LinkState` och `IpConfig`
- `NetworkSwitch`, `SwitchTier`, VLAN och förenklad reachability
- `PlayerGear`, reservdelar och underhållsåtgärder
- `Cable`
- `ThermalGrid`, `CoolingUnit` och `CoolingType`
- Typade ID:n:
  - `RackId`
  - `NodeId`
  - `CableId`
  - `SwitchId`
  - `CoolingId`

Simuleringsobjekten kan serialiseras med Serde.

### Dashboard

`ui/` innehåller:

- Layout med rackvy och telemetripanel
- Golvvy med 8×8 RGB-pixelsprites (8×4 terminaltecken), riktning, mjuk kamera och situationspanel
- Statusfärger för rack och förhandsvisning av rack eller CRAC framför spelaren
- Kylpanel med börvärde, fläkthastighet och filterunderhåll
- Rackvisualisering med U-platser, blankningspaneler och enheter över flera U
- Nodmarkering
- CPU-last, temperatur, effekt och PSU-status
- Port- och kabelpanel med länkstatus, transceivers och fysiska fel
- Servervy med inramad IP-display, diskfack och klickbar strömknapp med status samt PSU:er och fläktar
- Serverportar med större uttag, kabeltyp, motpart och färgkodad länkstatus
- Inventarievy med kategorier, mängder och specifikationer för verktyg och reservdelar
- Underhållspanel med ESD-status, reservdelar och komponentplatser
- BMC/SEL-händelselogg för vald server

Startvärlden kommer från `WorldState::demo()`; servertelemetrin förändras sedan
med simuleringen. Länkstatus och anslutningstester beräknas från fysiska
anslutningar och en förenklad routingmodell; löpande nätverkstrafik simuleras
ännu inte.
Spelet startar på en 20×12-karta med tre rack och två kylenheter.
Golvyn använder half-block-tecken och RGB-färger; en terminal med stöd för
truecolor rekommenderas. Rackens ljusdioder och aktiva CRAC-enheters visuella
kalluftsmarkeringar animeras.
Golvyn visar rackens nodstatus och temperatur. Gul rackfärg indikerar varning
(till exempel avstängd nod, temperatur på minst 65 °C eller förlorad redundans);
rött indikerar kritisk temperatur eller termisk avstängning. Tomma rack är grå.
Rumstemperatur, total IT- och kyleffekt samt PUE uppdateras varje tick.
PUE visas som `--` när IT-effekten är noll.
Spelaren kan inte gå genom väggar, rack eller kylenheter. Senaste riktningen
sparas även när rörelsen blockeras. Golvkartan, spelarens position och resten
av spelvärlden sparas tillsammans.
Orangevita rackytor är gångbara tills ett rack placeras.
Rackytorna i ett nytt spel ligger i grupper om fyra, med två rutor mellan
grupperna vågrätt och tre rutor mellan raderna lodrätt.
En placering kräver
fyra andra sammanhängande golv- eller rackytor vågrätt på samma rad; rack,
kylenheter och väggar bryter sekvensen. Nya spel börjar med tre rackskåp i
inventariet. Utplacerade rack är tomma, har 42U och dubbla PDU:er samt deltar
i simuleringen. Blankningspaneler kan installeras via underhållsvyn; montering
av servrar och switchar från inventariet är ännu inte implementerad.

### Simulering av ström och temperatur

- Simuleringen kör ett fast tick per sekund oberoende av tangenttryckningar.
- `RackSlot` representerar en U-plats; montering kontrollerar gränser och överlapp.
- Servrar startar via tre POST-tick. En fungerande PSU med aktiv PDU räcker;
  när båda matningarna försvinner stängs servern av och SEL-loggen behålls.
- CPU-last och effekt varierar deterministiskt med tid och serverroll.
  Aktiva PSU:er delar på serverns effekt.
- En förenklad värmemodell använder effekt, fläkthälsa, rackets insugstemperatur,
  blockeringsgrad och andel öppna U-platser.
- Vid 65 °C loggas en varning, vid 70 °C begränsas CPU-last till 50 %, och vid
  80 °C utlöses termisk avstängning. Återstart blockeras tills CPU:n svalnat
  under 65 °C. Gränser och beräkningar är spelmodeller, inte hårdvaruråd.
- Lagringsslitage över tid är ännu inte implementerat.

### Utrustning och Break/Fix

- Teknikerväskan innehåller ESD-armband, optisk effektmätare, fem
  engångsrengörare och ett begränsat lager av RAM, diskar, fläktar,
  transceivers, kablar och blankningspaneler. Nya spel har även en lös
  1U-server och en lös leaf-switch, två extra 32 GB RAM-moduler och fyra
  transceivers. Befintliga sparfiler behåller sitt lager; nya fält för lösa
  enheter blir tomma vid laddning av äldre sparfiler.
- Inventariet visar faktiska delar och deras tillstånd ur samma lager som
  underhåll och kabelhantering använder. Val med `Enter` är endast en
  tillfällig markering: montering direkt från inventariet är ännu inte
  implementerad. Diskmodell och CPU-modell är ännu inte modellerade.
- Markerat föremål visas som handritad pixelgrafik i detaljpanelen. Bilden
  döljs när terminalen är för liten, så att specifikationerna prioriteras.
- RAM-byte kräver avstängd server och ESD-armband. Försök utan skydd varnas
  innan bekräftelse; om det ändå genomförs förstörs den valda modulen och
  servern går till `Fault`. Kvittera med `Space` i rackläget, stäng av vid
  behov och ersätt RAM med ESD-armbandet på. Ingen reservdel förbrukas vid skadan.
- RAM-modellen har två kanaler med växelvis DIMM-platser. Summan av kapaciteten
  visas per kanal; start blockeras om kapaciteten är noll eller olika mellan
  kanalerna. Fläktar och diskar kan bytas medan servern kör.
- En blankningspanel förbrukas när den installeras på en tom U-plats och
  minskar rackets återcirkulation. Utbytta komponenter kasseras.
- Fiberrengöring förbrukar en rengörare. Effektmätaren visar beräknad mottagen
  dBm och dämpning baserat på motpartens sändare, kabellängd och smuts.
  Modellen använder 0,5 dB kontaktförlust, 0,003 dB/m för MMF/MPO
  (0,0004 dB/m för SMF) och upp till 5 dB smutsförlust; det är en
  spelapproximation, inte ett verkligt mätvärde.
- Anslutning i portpanelen förbrukar en reservkabel av vald typ; frånkoppling
  lägger tillbaka kabeln med dess kontaminering bevarad. `G` byter en
  SFP28-transceiver mot en reservdel.

### Spara och ladda

- `F5` sparar hela `WorldState`, inklusive utrustning, reservdelar och nätverk,
  som läsbar JSON i den OS-specifika lokala datamappen via `ProjectDirs`.
  Sökvägen visas efter sparning. Det finns en sparplats.
- `F9` visar en varning; tryck `F9` igen för att ersätta det aktuella spelet.
  Annan tangent eller vänsterklick avbryter. Laddning återgår till golvläget.
- Sparning skriver först en separat temporär fil och ersätter sedan sparfilen.
  Fel vid I/O eller ogiltiga data visas i terminalen; misslyckad laddning ändrar
  inte den aktuella spelvärlden.
- Äldre sparfiler utan racklager laddas med noll rack i lager och behåller sin
  ursprungliga golvkarta utan nya rackytor. Starta ett nytt spel för att prova
  rackplacering i demovärlden.

### Nätverk, Layer 1

- Servernas BMC- och SFP28-portar har stabila port-ID:n. Kablar kan anslutas,
  kopplas loss, rengöras och dras om i portpanelen. Demovärlden innehåller en
  smutsig fiber mellan NODE-01 och NODE-02 som kan rengöras.
- Cat6A, DAC, OM4, OS2 och MPO valideras för kontakt, port och räckvidd.
  Antagna maxlängder är 100 m för Cat6A, OM4 och MPO, 5 m för DAC och
  10 000 m för OS2. DAC är begränsad till samma rack.
- Längden är en spelapproximation: 0,5 m slack plus 0,04445 m per U-skillnad
  och 1 m per horisontellt eller vertikalt kartsteg mellan rack.
- Fiber kräver matchande transceivers i båda ändar; fel media, saknad transceiver
  och smuts över 30 % visas som länkfel. Portarnas adminläge påverkar båda ändar.
  Vanliga NIC:ar kräver en startad server; BMC fungerar även när servern är
  avstängd, så länge minst en PSU och dess PDU har ström.
- Varje oordnad kabel bidrar med 0,1 till blockeringen i varje berört rack,
  högst 1,0. En kabel inom samma rack räknas bara en gång. Dragningen uppdateras
  direkt vid anslutning, omdragning och frånkoppling.

### Switchar, Spine-Leaf och OOB

- Varje rack har en leaf-switch på U42. Två spine-switchar på U41 är anslutna
  till samtliga leaf-switchar. En separat OOB-switch på U41 i RACK-03 ansluter
  servernas BMC-portar. Produktionsportar kan inte anslutas till OOB-switchar,
  och en spine kan endast anslutas till leaf-switchar.
- NODE-01:s `eth1` och NODE-03:s `eth0` är anslutna till sina leaf-switchar
  och kan användas för ping mellan rack. NODE-04 är initialt avstängd.
  Den äldre smutsiga direktlänken mellan NODE-01:s `eth0` och NODE-02:s `eth0`
  finns kvar för felsökning.
- Varje switch kräver minst en aktiv rack-PDU. Dess effekt delas mellan aktiva
  PDU:er och ingår i rackvärme och PUE. BMC är nåbar när OS är avstängt om
  BMC, OOB-switch och deras länkar har ström.
- Ping kontrollerar IP/CIDR, samma VLAN, switcharnas VLAN, fysiska länkar och
  giltiga, olika ASN mellan varje leaf och spine. Flera fungerande spine-vägar
  ger ECMP; en stabil hash av IP-par väljer en väg och ett fel på en väg gör
  att en annan kan användas.
- Routing är en spelmodell: eBGP-grannar och tillgängliga vägar härleds direkt
  från konfiguration och länkar; inga verkliga BGP-sessioner, route updates
  eller paket simuleras. Ping stöder samma subnät och VLAN samt OOB-switchens
  managementadress, men gateway-routing mellan subnät är ännu inte modellerad.
  Managementswitchens inbyggda adress använder `/24` och OOB-VLAN 99 i demon.

### Kylning och PUE

- Två kompressorbaserade CRAC-enheter finns på golvet och kan inspekteras.
- Kylmodellen stöder även CRAH och rear-door-värmeväxlare. En rear-door-enhet
  kopplas till ett `RackId` och kyler det rackets frånluft; den finns ännu inte
  installerad i demovärlden. CRAH- och rear-door-typer kan ännu inte väljas i UI.
- Kyleffekten ökar med fläkthastighet och temperaturskillnaden till börvärdet,
  upp till enhetens kapacitetsgräns. Igensatta filter minskar effekten och
  smutsas långsamt ned när fläkten går. Filter kan bytas i kylpanelen.
- Rumstemperaturen ändras efter skillnaden mellan IT-värme och kyleffekt med
  en antagen termisk massa på 300 kJ/°C. Öppna U-platser och luftflödesblockering
  ökar återcirkulationen; blankningspaneler minskar den.
- PUE beräknas som `(IT-effekt + kylenheternas eleffekt) / IT-effekt`. Övriga
  fastighetslaster och extern kylvattenproduktion ingår inte. Modellen är en
  spelapproximation, inte en dimensionerings- eller mätmodell.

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

- Golv- och rackläge: `I` öppnar inventariet. `←` / `→` eller `Tab` byter
  kategori; `↑` / `↓`, `k` / `j`, mushovring eller klick väljer föremål.
  `W` växlar ESD-armband,
  och `Enter` växlar markerat ESD-armband eller markerar ett annat föremål
  för framtida montering. `I` eller `Esc` återgår till föregående vy.
- Golvläge: `WASD` eller piltangenterna flyttar; `E` inspekterar racket eller kylenheten framför spelaren.
- Golvläge: vänd dig mot en orangevit rackyta och tryck `P` för att placera ett rack.
- Rackläge: `↑` / `↓` eller `k` / `j` väljer nod; `Space` slår på/av vald nod.
- Rackläge: `Page Up` / `Page Down` bläddrar bland U-platser; `Home` / `End` går till toppen / botten.
- Rackläge: `N` öppnar den valda serverns framsida.
- Servervy: `Tab` eller klick på vändknappen växlar mellan fram- och baksida.
  Vändknappen finns längst upp till höger. `Esc` återgår till racket.
- Serverns framsida: `↑` / `↓` väljer port för LCD:n; `I` eller klick på LCD:n
  redigerar IP som `IP/CIDR,VLAN[,GATEWAY]`. `Ctrl+U` tömmer, `Enter` sparar
  och `Esc` avbryter. `Space` eller klick på `[ PWR ]` växlar serverns ström.
- Serverns baksida: `←` / `→` eller klick väljer serverport. `X`, `C`, `G`,
  `V` och `A` utför samma portåtgärder som i portpanelen. `Enter` öppnar
  portpanelen för kabelmål, `P` för pingmål och `L` öppnar hela portlistan.
  `Esc` i portpanelen återgår till serverns baksida. På smala skärmar visas
  ett urval av portarna; markeringen kan flyttas till övriga med piltangenterna.
- Rackläge: `B` öppnar underhåll för vald server och rack. I underhållsläget
  väljer `↑` / `↓` komponent eller tom U-plats, `Enter` byter/installerar och
  `W` växlar ESD-armband. `Esc` återgår till racket.
- Portpanelen: `↑` / `↓` väljer port, `Enter` väljer de två kabeländarna,
  `T` byter kabeltyp och `R` väljer ordnad/oordnad dragning för nästa kabel.
  `Z` avbryter ett påbörjat val.
- Portpanelen: `X` kopplar loss, `C` rengör fiber, `G` byter transceiver,
  `V` ändrar kabeldragning och `A` växlar portens adminläge. `Esc` återgår.
- Portpanelen: `I` redigerar vald ports IP som `IP/CIDR,VLAN[,GATEWAY]`;
  `Ctrl+U` tömmer fältet, `Enter` sparar och `Esc` avbryter. Exempel:
  `10.0.0.20/24,10`.
- Portpanelen: `P` väljer först källport och sedan målport för ping. Välj
  exempelvis NODE-01 `eth1` och NODE-03 `eth0`. För management-gateway används
  en port på OOB-SW-01 som mål. `Z` avbryter påbörjat portval.
- Rackläge: `Esc`, `E` eller `Backspace` återgår till golvet.
- Kylläge: `↑` / `↓` ändrar börvärdet (14–28 °C), `←` / `→` ändrar fläkten
  (0–100 %), och `R` byter filter. `Esc`, `E` eller `Backspace` går tillbaka.
- `Q` avslutar spelet.
- `F5` sparar; `F9` följt av `F9` laddar och ersätter nuvarande spel.

## Verifiering

Följande kommandon har körts utan fel eller varningar:

```powershell
cargo fmt --check
cargo test
cargo check
```

Automatiserade tester täcker bland annat förflyttning, U-montering, last,
temperaturskydd, matningsredundans, POST, kylbalans, filter, PUE,
serialisering, VLAN, ECMP, OOB, IP-inmatning, servervyns muskontroller och
kabelgrafik, underhåll, save/load och rendering.

## Inte implementerat ännu

Följande delar från arkitekturen återstår:

- Detaljerad CRAC- och airflow-simulering
- Verkliga BGP-sessioner, gateway-routing och inter-VLAN-routing
- Tray congestion och nätverkstrafik
- Trait-baserade hårdvaruegenskaper
- Lagringsslitage och mer detaljerad minnesmodell

## Rekommenderad nästa utvecklingsordning

1. Utöka nätverks- och kylsimuleringen stegvis.
2. Utöka komponentmodellen och inför lagringsslitage.
3. Bygg ut uppdrag, felgenerering och spelprogression.
