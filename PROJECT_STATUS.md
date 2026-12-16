# FAS 20: Beställningskontor och varumottagning

- Demokartan har ett beställningskontor och en lastkaj öster om serverhallen, med gångbara dörrar och inspekterbara terminal- och pallrutor.
- `E` vid terminalen öppnar katalogen. `Tab` byter kategori, pilarna väljer artikel och antal, och `Enter` beställer; flikar, rader och knappar kan även klickas.
- Ordrar betalas vid beställning, anländer efter ett antal tick och hämtas vid pallen med `Enter` eller `A`. Leveranser och saldo sparas.
- Äldre sparfiler laddas utan ändring av planlösningen; den nya flygeln finns i nya spel.

# FAS 19 (steg 1): Dynamisk karta och zoner

- Golvkartan har dynamiska dimensioner, rumszoner, rumsbyggare och gångbara dörrar; den ursprungliga startkartan är oförändrad.
- Serverhallens termik och PUE omfattar endast dess egna rack och kylenheter. Kontor och lastkaj har egna fasta rumstemperaturer.
- Golvvyn renderar endast synliga rutor, visar zonernas golvutseende och spelarens aktuella zon.
- Äldre sparfiler utan zondata migreras till serverhallens standardzon.

# FAS 18: Kundportar och snabbkabling

- Kund-demarc har flera portar med individuella länkar, IP-inställningar och portåtgärder. Äldre sparfiler med en kundport kan fortfarande laddas.
- Kundvyn visar kontraktets IP, subnät, gateway och VLAN samt serverns nätverksmatchning. Portmenyn visar anslutningar och stöder tangentbord och mus.
- `F` öppnar den externa rackväljaren med vald kundport som låst källa; `Enter` öppnar portpanelen och `X/G/C/A` utför portåtgärder.
- SLA kontrollerar vald kundport eller en aktiv port på kontraktets VLAN och verifierar nätverksvägen till servern.

# FAS 17: Visuell extern rackväljare

- `[X] Koppla till extern` i snabbkabling visar datacentergolvet och förhandsgranskar markerat racks enheter och kompatibla portar.
- `WASD`/piltangenter eller mushovring flyttar en separat markör; `Enter`/klick väljer rack och `Esc`/Tillbaka avbryter utan att flytta spelaren.
- Golvkartan har större rutor och följer markören. Mushjulet flyttar markören vertikalt och `Shift` + mushjul horisontellt.
- Avståndet visas som ett uppskattat spann beroende på U-plats; DAC mellan rack är inte tillåtet enligt befintliga kablingsregler.

# FAS 16: Snabbkabling från switch

- `F` eller `[F] Snabbkabling` på switchens baksida öppnar en racköversikt, kabelväljare och målportar.
- `W/S` väljer enhet, `Q/E` byter rack, pilarna väljer kabel, `A/D` väljer port och `Enter` ansluter. `R` växlar kabeldragning, `Tab` väljer nästa lediga källport och `Esc` återgår.
- Mushovring, klick och mushjul stöds; kompatibilitet och avstånd visas innan anslutning. Den befintliga anslutningslogiken hanterar lager och luftflöde.

# FAS 15: Kategoribaserad rackmontering

- Place Mode använder tvåstegsnavigering mellan Servrar/Switchar och deras lösa enheter.
- Mushovring och musknappar väljer kategorier, objekt och back/navigation.
- Rackinspektionen visar handritad pixel-art och håller batch-montering inom vald kategori.
- Monteringspanelen ger plats åt hela inventariespriten och namnet på vald enhet.
- Små terminaler prioriterar listan och döljer sprite-förhandsvisningen utan layoutfel.

# FAS 14: Direktmontering i rackvyn

- Tomma U-platser har en klickbar `[ Montera enhet ]`-knapp och genvägen `M`.
- Place Mode visar lösa servrar och switchar, placeringsvalidering, status samt `[ Place out ]`/`[ Cancel ]`.
- U-markören flyttar förhandsvisningen; mus, mushjul och tangentbord stöder val av enhet och rackposition.
- Blinkande giltig/ogiltig förhandsvisning täcker enhetens U-höjd. Montering använder världens befintliga mount-flöde och stannar i Place Mode för batchmontering.

# Projektstatus

## Switchvyn

- VLAN-listan styrs med WASD och portlistan med piltangenterna. `I` lägger till VLAN och `Delete` tar bort valt VLAN.
- Valda rader förblir synliga även när listorna är längre än panelerna.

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
