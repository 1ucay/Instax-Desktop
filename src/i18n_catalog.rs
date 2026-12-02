// Generated from assets/i18n/catalog.json.
pub(super) fn lookup(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        " / 10 filmů" => (" / 10 sheets", " / 10 Filmblätter"),
        " Firmware 0100: tisk je blokován. Aktualizujte firmware oficiální aplikací." => (
            " Firmware 0100: printing is blocked. Update using the official app.",
            " Firmware 0100: Druck gesperrt. Aktualisieren Sie die Firmware mit der offiziellen App.",
        ),
        " ověřené balíky" => (" verified packages", " geprüfte Pakete"),
        " rozdíly" => (" differences", " Unterschiede"),
        " · Pozor: zdrojová IP není v 192.168.0.x. Pokud nepoužíváte proxy/router, připojte Wi-Fi INSTAX." => {
            (
                " · Warning: source IP is outside 192.168.0.x. Unless using a proxy/router, connect to INSTAX Wi-Fi.",
                " · Warnung: Quell-IP liegt außerhalb 192.168.0.x. Ohne Proxy/Router INSTAX-WLAN verbinden.",
            )
        }
        " · alespoň jeden kanál na 0/255: " => (
            " · at least one channel at 0/255: ",
            " · mindestens ein Kanal bei 0/255: ",
        ),
        " · nabíjení" => (" · charging", " · lädt"),
        " · neopakujte tisk s novým ID." => (
            " · do not retry print with a new ID.",
            " · Druck nicht mit neuer ID wiederholen.",
        ),
        " · ověřuji stav stejné úlohy" => (
            " · checking status of the same job",
            " · Status desselben Auftrags wird geprüft",
        ),
        " · téměř bílá: " => (" · near white: ", " · fast weiß: "),
        "(úroveň)" => ("(level)", "(Stufe)"),
        "/ 10 filmů" => ("/ 10 sheets", "/ 10 Filmblätter"),
        "01  Připojení" => ("01  Connect", "01  Verbindung"),
        "01 Připojení" => ("01 Connect", "01 Verbindung"),
        "01  Připojení" => ("01  Connect", "01  Verbinden"),
        "02  Fotografie" => ("02  Photo", "02  Foto"),
        "02 Fotografie" => ("02 Photo", "02 Foto"),
        "02  Fotografie" => ("02  Photo", "02  Foto"),
        "03  Tisk" => ("03  Print", "03  Druck"),
        "03 Tisk" => ("03 Print", "03 Druck"),
        "03  Tisk" => ("03  Print", "03  Drucken"),
        "0x1000 (offline příklad): {hex}" => (
            "0x1000 (offline example): {hex}",
            "0x1000 (Offline-Beispiel): {hex}",
        ),
        "1 · Barevná tabulka" => ("1 · Color lookup table", "1 · Farbtabelle"),
        "2 · Testovací fotografie" => ("2 · Test photo", "2 · Testfoto"),
        "3 bloky × {} hodnot u16 (pořadí bloků, ne potvrzené RGB kanály)" => (
            "3 blocks × {} u16 values (block order, not verified RGB channels)",
            "3 Blöcke × {} u16-Werte (Blockreihenfolge, keine bestätigten RGB-Kanäle)",
        ),
        "3D LUT · offline porovnání" => {
            ("3D LUT · offline comparison", "3D LUT · Offline-Vergleich")
        }
        "3D LUT · výzkumný náhled" => ("3D LUT · research preview", "3D LUT · Analysevorschau"),
        "4F délka" => ("4F length", "4F-Länge"),
        "4F neodpovídá ověřenému profilu" => (
            "4F does not match verified profile",
            "4F entspricht nicht dem geprüften Profil",
        ),
        "51 neodpovídá 1600 B" => ("51 does not match 1600 B", "51 entspricht nicht 1600 B"),
        "6 hodnot i32: {knots:?}" => ("6 i32 values: {knots:?}", "6 i32-Werte: {knots:?}"),
        "9 trojic f64 + 9 dalších hodnot" => (
            "9 f64 triples + 9 more values",
            "9 f64-Tripel + 9 weitere Werte",
        ),
        "API token · platí do zastavení serveru" => (
            "API token · valid until server stops",
            "API-Token · gültig bis zum Serverstopp",
        ),
        "APK / ZIP / Intel HEX · kontrolní součty, adresní rozsah, SHA-256 a porovnání s dříve analyzovanými obrazy. Bez zápisu do tiskárny. Shoda hashe není ověření podpisu ani nejnovější verze." => {
            (
                "APK / ZIP / Intel HEX · checksums, address range, SHA-256 and comparison with previously analyzed images. No printer writes. A hash match does not verify signature or latest version.",
                "APK / ZIP / Intel HEX · Prüfsummen, Adressbereich, SHA-256 und Vergleich mit früher analysierten Images. Kein Schreibzugriff auf Drucker. Hash-Treffer bestätigt weder Signatur noch neueste Version.",
            )
        }
        "AWB tabulka: odlišné hodnoty" => (
            "AWB table: differing values",
            "AWB-Tabelle: abweichende Werte",
        ),
        "AWB: tři bloky po 31 hodnotách a exponenciální tabulka." => (
            "AWB: three blocks of 31 values and an exponential table.",
            "AWB: drei Blöcke mit je 31 Werten und eine Exponentialtabelle.",
        ),
        "Adresa tiskárny (ne PC)" => ("Printer address (not PC)", "Druckeradresse (nicht PC)"),
        "Akcent" => ("Accent", "Akzent"),
        "Aktivní při nečinnosti" => ("Active while idle", "Im Leerlauf aktiv"),
        "Aktivní spojení:" => ("Active connection:", "Aktive Verbindung:"),
        "Aktivní spojení: " => ("Active connection: ", "Aktive Verbindung: "),
        "Aktivní tiskárna" => ("Active printer", "Aktiver Drucker"),
        "Aktuální model" => ("Current model", "Aktuelles Modell"),
        "Aktuálně připojeno" => ("Currently connected", "Aktuell verbunden"),
        "Alespoň jeden kanál na 0/255: {:.1} %" => (
            "At least one channel at 0/255: {:.1} %",
            "Mindestens ein Kanal bei 0/255: {:.1} %",
        ),
        "Analyzovat pouze aktuální výřez" => (
            "Analyze current crop only",
            "Nur aktuellen Ausschnitt analysieren",
        ),
        "Analýza skončila bez výsledku" => (
            "Analysis ended without a result",
            "Analyse ohne Ergebnis beendet",
        ),
        "Ano" => ("Yes", "Ja"),
        "Aplikace každých 10 sekund prodlužuje časovač příkazem B8/01 z originální INSTAX SHARE aplikace. Nastavení tiskárny se nemění. Pokud příkaz není potvrzen, funguje pouze kontrola spojení." => {
            (
                "The app extends the timer every 10 seconds using B8/01 from INSTAX SHARE. Printer settings are unchanged. Without acknowledgment only connection checks work.",
                "Die App verlängert den Timer alle 10 Sekunden mit B8/01 aus INSTAX SHARE. Druckereinstellungen bleiben unverändert. Ohne Bestätigung erfolgt nur die Verbindungsprüfung.",
            )
        }
        "Aplikace skončila před potvrzením výsledku. Zkontrolujte tiskárnu ručně." => (
            "App exited before outcome confirmation. Check printer manually.",
            "App vor Ergebnisbestätigung beendet. Drucker manuell prüfen.",
        ),
        "Aplikují se až na přesný tiskový náhled." => (
            "Applied only to the exact print preview.",
            "Werden erst auf die exakte Druckvorschau angewendet.",
        ),
        "Auto ověří USB → Wi-Fi → Bluetooth LE. Neúspěšný handshake neznamená připojeno." => {
            (
                "Auto checks USB → Wi-Fi → Bluetooth LE. A failed handshake is not a connection.",
                "Auto prüft USB → WLAN → Bluetooth LE. Ein fehlgeschlagener Handshake gilt nicht als verbunden.",
            )
        }
        "Auto tón výřezu" => ("Auto crop tone", "Automatischer Ausschnitton"),
        "Auto vyvážení bílé" => ("Auto white balance", "Automatischer Weißabgleich"),
        "Automaticky" => ("Automatic", "Automatisch"),
        "Automaticky detekovat" => ("Auto-detect", "Automatisch erkennen"),
        "Automaticky podle systému" => ("Automatic (system)", "Automatisch (System)"),
        "Automaticky zjištěno {} Link USB portů. Pouze detekce; otevřete ruční diagnostiku." => {
            (
                "Automatically detected {} Link USB ports. Detection only; open manual diagnostics.",
                "{} Link-USB-Ports automatisch erkannt. Nur Erkennung; manuelle Diagnose öffnen.",
            )
        }
        "Automaticky znovu připojit vybranou Wi-Fi INSTAX" => (
            "Automatically reconnect selected INSTAX Wi-Fi",
            "Gewähltes INSTAX-WLAN automatisch neu verbinden",
        ),
        "Automatická detekce ·" => ("Auto detection ·", "Automatische Erkennung ·"),
        "Automatická expozice" => ("Auto exposure", "Automatische Belichtung"),
        "Automatické a prostorové korekce" => (
            "Automatic and spatial corrections",
            "Automatische und räumliche Korrekturen",
        ),
        "Automatické prodlužování každých 10 s v době nečinnosti. Skutečné uspání nelze zaručit." => {
            (
                "Automatic extension every 10 s while idle. Preventing sleep is not guaranteed.",
                "Automatische Verlängerung alle 10 s im Leerlauf. Das Verhindern des Schlafmodus ist nicht garantiert.",
            )
        }
        "Automatické prodlužování není pro tento model dostupné." => (
            "Automatic extension is unavailable for this model.",
            "Automatische Verlängerung ist für dieses Modell nicht verfügbar.",
        ),
        "Automatické prodlužování není pro tento model ověřeno. V diagnostice lze zkusit jednorázové prodloužení při nečinnosti." => {
            (
                "Automatic extension is not verified for this model. Diagnostics offers a one-shot extension while idle.",
                "Die automatische Verlängerung ist für dieses Modell nicht verifiziert. In der Diagnose ist ein einmaliger Versuch im Leerlauf möglich.",
            )
        }
        "Automatické vyvážení bílé" => ("Auto white balance", "Automatischer Weißabgleich"),
        "Automatický tón výřezu" => ("Auto crop tone", "Automatischer Ausschnitton"),
        "Autorizované Bluetooth tiskárny" => (
            "Authorized Bluetooth printers",
            "Autorisierte Bluetooth-Drucker",
        ),
        "Autorizované porty USB" => ("Authorized USB ports", "Autorisierte USB-Anschlüsse"),
        "Autorizované porty:" => ("Authorized ports:", "Autorisierte Anschlüsse:"),
        "Autorizováno · model zatím nepotvrzen" => (
            "Authorized · model not confirmed yet",
            "Autorisiert · Modell noch nicht bestätigt",
        ),
        "B bez změny rozlišení" => {
            ("B without changing resolution", "B ohne Auflösungsänderung")
        }
        "B0 ACK délka" => ("B0 ACK length", "B0-ACK-Länge"),
        "B8 délka" => ("B8 length", "B8-Länge"),
        "BLE historie nedostupná:" => ("BLE history unavailable:", "BLE-Verlauf nicht verfügbar:"),
        "BLE odpojeno" => ("BLE disconnected", "BLE getrennt"),
        "BLE odpojeno po tiskovém příkazu" => (
            "BLE disconnected after print command",
            "BLE nach Druckbefehl getrennt",
        ),
        "BLE preflight neprošel" => ("BLE preflight failed", "BLE-Vorprüfung fehlgeschlagen"),
        "BLE připojeno · diagnostika" => {
            ("BLE connected · diagnostics", "BLE verbunden · Diagnose")
        }
        "BLE připojeno · experimentální tisk" => (
            "BLE connected · experimental printing",
            "BLE verbunden · experimenteller Druck",
        ),
        "BLE rastr délka" => ("BLE resolution length", "BLE-Auflösungslänge"),
        "BLE relace invalidována" => ("BLE session invalidated", "BLE-Sitzung ungültig"),
        "BLE relace není dostupná" => ("BLE session unavailable", "BLE-Sitzung nicht verfügbar"),
        "BLE spojení ztraceno během diagnostiky" => (
            "BLE connection lost during diagnostics",
            "BLE-Verbindung während Diagnose verloren",
        ),
        "BLE stav délka" => ("BLE status length", "BLE-Statuslänge"),
        "BLE text délka" => ("BLE text length", "BLE-Textlänge"),
        "BLE timeout" => ("BLE timeout", "BLE-Zeitüberschreitung"),
        "BLE tiskárna není ověřená" => {
            ("BLE printer not verified", "BLE-Drucker nicht geprüft")
        }
        "BLE write nepodporován" => ("BLE write unsupported", "BLE-Schreiben nicht unterstützt"),
        "BLE · blok" => ("BLE · block", "BLE · Block"),
        "BLE · ruším testovací obraz" => (
            "BLE · cancelling test image",
            "BLE · Testbild wird verworfen",
        ),
        "BLE · čekám na potvrzení výtisku" => (
            "BLE · waiting for print confirmation",
            "BLE · warte auf Druckbestätigung",
        ),
        "Bajtů (Mini)" => ("Bytes (Mini)", "Bytes (Mini)"),
        "Barevná varianta (raw)" => ("Color variant (raw)", "Farbvariante (raw)"),
        "Barevné korekce" => ("Color adjustments", "Farbkorrekturen"),
        "Barevné presety" => ("Color presets", "Farbpresets"),
        "Barevné předvolby" => ("Accent presets", "Farbvorgaben"),
        "Barva rozhraní" => ("Interface color", "Oberflächenfarbe"),
        "Baterie" => ("Battery", "Akku"),
        "Baterie: {}/3{}" => ("Battery: {}/3{}", "Akku: {}/3{}"),
        "Bez LUT" => ("Without LUT", "Ohne LUT"),
        "Bez LUT (srovnávací základ)" => {
            ("Without LUT (baseline)", "Ohne LUT (Vergleichsbasis)")
        }
        "Bez druhé transformace" => ("No second transformation", "Keine zweite Transformation"),
        "Bez připojené tiskárny" => ("No printer connected", "Kein Drucker verbunden"),
        "Bez tiskového profilu" => ("No printing profile", "Kein Druckprofil"),
        "Bez tiskárny" => ("No printer", "Kein Drucker"),
        "Blok" => ("Block", "Block"),
        "Blok {}: {} hodnot, min {:?}, max {:?}" => (
            "Block {}: {} values, min {:?}, max {:?}",
            "Block {}: {} Werte, Min {:?}, Max {:?}",
        ),
        "Bloky" => ("Blocks", "Blöcke"),
        "Bluetooth tisk je experimentální. Během fyzického tisku neposíláme stavové dotazy." => {
            (
                "Bluetooth printing is experimental. Status queries are paused during physical printing.",
                "Bluetooth-Druck ist experimentell. Während des Druckvorgangs werden keine Statusabfragen gesendet.",
            )
        }
        "Bluetooth tiskárna" => ("Bluetooth printer", "Bluetooth-Drucker"),
        "Bluetooth zařízení" => ("Bluetooth devices", "Bluetooth-Geräte"),
        "Bluetooth · JPEG není hlášen, tisk blokován." => (
            "Bluetooth · JPEG not reported, printing blocked.",
            "Bluetooth · JPEG nicht gemeldet, Druck gesperrt.",
        ),
        "Bluetooth · experimentální tisk" => (
            "Bluetooth · experimental printing",
            "Bluetooth · experimenteller Druck",
        ),
        "Bluetooth · experimentální tisk, dosud fyzicky neověřený." => (
            "Bluetooth · experimental printing, not physically verified.",
            "Bluetooth · experimenteller Druck, noch nicht am Gerät geprüft.",
        ),
        "Bluetooth · pouze diagnostika" => {
            ("Bluetooth · diagnostics only", "Bluetooth · nur Diagnose")
        }
        "Bluetooth · pouze diagnostika tohoto modelu." => (
            "Bluetooth · diagnostics only for this model.",
            "Bluetooth · nur Diagnose für dieses Modell.",
        ),
        "Bluetooth · {} kandidátů" => ("Bluetooth · {} candidates", "Bluetooth · {} Kandidaten"),
        "Bluetooth: automatická ochrana zatím vypnuta. Link WIDE má jednorázový test 0102/03 v diagnostice." => {
            (
                "Bluetooth: automatic keep-awake is disabled for now. Link WIDE has a one-shot 0102/03 test in diagnostics.",
                "Bluetooth: automatisches Wachhalten derzeit deaktiviert. Link WIDE hat einen einmaligen 0102/03-Test in der Diagnose.",
            )
        }
        "Břidlicová" => ("Slate", "Schiefergrau"),
        "C0 délka" => ("C0 length", "C0-Länge"),
        "C1 délka" => ("C1 length", "C1-Länge"),
        "C3 kód" => ("C3 code", "C3-Code"),
        "C4 chybný index" => ("C4 invalid index", "C4 ungültiger Index"),
        "CPU" => ("CPU", "CPU"),
        "Celkem výtisků" => ("Total prints", "Drucke gesamt"),
        "Celá obrazovka" => ("Fullscreen", "Vollbild"),
        "Cesta" => ("Path", "Pfad"),
        "Chování aplikace" => ("Application behavior", "App-Verhalten"),
        "Chování okna a ikony v oznamovací oblasti." => (
            "Window and notification area behavior.",
            "Verhalten von Fenster und Infobereich.",
        ),
        "Chyba fotografie." => ("Photo error.", "Fotofehler."),
        "Chyba fotografie:" => ("Photo error:", "Fotofehler:"),
        "Chyba mechanismu" => ("Mechanism fault", "Mechanikfehler"),
        "Chybný ACK bloku" => ("Invalid block ACK", "Ungültiges Block-ACK"),
        "Chybí manifest" => ("Manifest missing", "Manifest fehlt"),
        "Chybí tisková GATT služba 70954782. Ukončete mobilní aplikaci, zapněte tiskárnu znovu a vyberte BLE/IOS. Diagnostika obsahuje dostupné povolené služby." => {
            (
                "Print GATT service 70954782 is missing. Close the mobile app, restart the printer and select BLE/IOS. Diagnostics lists the available permitted services.",
                "GATT-Druckdienst 70954782 fehlt. Mobile App schließen, Drucker neu starten und BLE/IOS wählen. Die Diagnose enthält die verfügbaren erlaubten Dienste.",
            )
        }
        "DAT parametry" => ("DAT parameters", "DAT-Parameter"),
        "DATA typ 0x{:08X}" => ("DATA type 0x{:08X}", "DATA-Typ 0x{:08X}"),
        "Další fotografie" => ("Next photo", "Nächstes Foto"),
        "Další obrazové volby (raw)" => (
            "Additional picture options (raw)",
            "Weitere Bildoptionen (raw)",
        ),
        "Datové spojení aktivní" => ("Data connection active", "Datenverbindung aktiv"),
        "Dekodér ukončen bez výsledku" => (
            "Decoder ended without a result",
            "Decoder ohne Ergebnis beendet",
        ),
        "Dekódování fotografie…" => ("Decoding photo…", "Foto wird decodiert…"),
        "Desktop i web · až 60 pokusů · lokální náhledy. Správa a mazání v desktopové aplikaci." => {
            (
                "Desktop and web · up to 60 attempts · local previews. Manage and delete in the desktop app.",
                "Desktop und Web · bis zu 60 Versuche · lokale Vorschauen. Verwaltung und Löschen in der Desktop-App.",
            )
        }
        "Diagnostika" => ("Diagnostics", "Diagnose"),
        "Diagnostika protokolu" => ("Protocol diagnostics", "Protokolldiagnose"),
        "Diagnostika připojené tiskárny" => (
            "Connected printer diagnostics",
            "Diagnose des verbundenen Druckers",
        ),
        "Diagnostika tiskárny" => ("Printer diagnostics", "Druckerdiagnose"),
        "Diagnostika zjistila neplatné spojení; ověřte tiskárnu ručně." => (
            "Diagnostics detected an invalid connection; verify printer manually.",
            "Diagnose hat ungültige Verbindung erkannt; Drucker manuell prüfen.",
        ),
        "Diagnostika zkopírována" => ("Diagnostics copied", "Diagnose kopiert"),
        "Digitální hodnoty mohou být záměrné; nejde o simulaci filmu ani důvod blokovat tisk." => {
            (
                "Digital values may be intentional; this is not film simulation or a reason to block printing.",
                "Digitale Werte können beabsichtigt sein; keine Filmsimulation und kein Grund zur Drucksperre.",
            )
        }
        "Digitální hodnoty mohou být záměrné; nejde o simulaci filmu." => (
            "Digital values may be intentional; not a film simulation.",
            "Digitale Werte können beabsichtigt sein; keine Filmsimulation.",
        ),
        "Dokončuji předchozí měření…" => (
            "Finishing previous measurement…",
            "Vorherige Messung wird beendet…",
        ),
        "Dokumentace API ↗" => ("API documentation ↗", "API-Dokumentation ↗"),
        "Doostření detailů" => ("Detail sharpening", "Detailschärfung"),
        "Dostupnost závisí na připojené tiskárně." => (
            "Availability depends on the connected printer.",
            "Die Verfügbarkeit hängt vom verbundenen Drucker ab.",
        ),
        "Dočasné prodlužování časovače nemění uložené nastavení." => (
            "Temporary timer extension does not change saved settings.",
            "Vorübergehende Timerverlängerung ändert keine gespeicherten Einstellungen.",
        ),
        "Došel film" => ("Out of film", "Film leer"),
        "Druhá transformace (volitelná)" => (
            "Second transformation (optional)",
            "Zweite Transformation (optional)",
        ),
        "Duplicitní ACK" => ("Duplicate ACK", "Doppeltes ACK"),
        "Duplicitní název:" => ("Duplicate name:", "Doppelter Name:"),
        "Duplicitní název: " => ("Duplicate name: ", "Doppelter Name: "),
        "Duplicitní parametr" => ("Duplicate parameter", "Doppelter Parameter"),
        "Délka SHARE" => ("SHARE length", "SHARE-Länge"),
        "Experimentální Link USB / Bluetooth Classic (COM)" => (
            "Experimental Link USB / Bluetooth Classic (COM)",
            "Experimentell: Link USB / Bluetooth Classic (COM)",
        ),
        "Experimentální RGB transformace z research Mini Link 7.1.1. Nejde o ověřený filmový profil ani režim Rich/Natural. Tisková data se nemění." => {
            (
                "Experimental RGB transform from Mini Link 7.1.1 research. This is not a verified film profile or Rich/Natural mode. Print data remains unchanged.",
                "Experimentelle RGB-Transformation aus der Mini Link 7.1.1-Analyse. Kein verifiziertes Filmprofil oder Rich/Natural-Modus. Druckdaten bleiben unverändert.",
            )
        }
        "Experimentální servisní funkce; vyžadují výběr kompatibilní tiskárny." => (
            "Experimental service functions; select a compatible printer.",
            "Experimentelle Servicefunktionen; wählen Sie einen kompatiblen Drucker.",
        ),
        "Experimentální servisní režim pro Mini Link 1–3. BE může dočasně změnit režim tiskárny. Bez obrazových dat a bez tisku." => {
            (
                "Experimental service mode for Mini Link 1–3. BE may temporarily change printer mode. No image data or printing.",
                "Experimenteller Servicemodus für Mini Link 1–3. BE kann den Druckermodus vorübergehend ändern. Keine Bilddaten und kein Druck.",
            )
        }
        "Experimentální tisk: Mini Link 1–3, Square Link a Link WIDE. Mini Link+ a Link WIDE 2: pouze diagnostika. Vyberte tiskárnu s rozhraním BLE; pokud nabízí BLE/IOS a ANDROID, zvolte BLE/IOS." => {
            (
                "Experimental printing: Mini Link 1–3, Square Link and Link WIDE. Mini Link+ and Link WIDE 2: diagnostics only. Select the BLE printer; if BLE/IOS and ANDROID are offered, choose BLE/IOS.",
                "Experimenteller Druck: Mini Link 1–3, Square Link und Link WIDE. Mini Link+ und Link WIDE 2: nur Diagnose. Wählen Sie den BLE-Drucker; falls BLE/IOS und ANDROID angeboten werden, wählen Sie BLE/IOS.",
            )
        }
        "Experimentální transformace RGB · pořadí os a interpolace nejsou ověřené jako originální algoritmus. Tisková data se nemění." => {
            (
                "Experimental RGB transformation · axis order and interpolation are not verified as the original algorithm. Print data is unchanged.",
                "Experimentelle RGB-Transformation · Achsenreihenfolge und Interpolation sind nicht als Originalalgorithmus verifiziert. Druckdaten bleiben unverändert.",
            )
        }
        "Export JSON" => ("Export JSON", "JSON exportieren"),
        "Export PNG" => ("Export PNG", "PNG exportieren"),
        "Export diagnostiky: {e}" => ("Diagnostics export: {e}", "Diagnoseexport: {e}"),
        "Export náhledu PNG" => ("Export preview PNG", "Vorschau-PNG exportieren"),
        "Export náhledu selhal" => ("Preview export failed", "Vorschau-Export fehlgeschlagen"),
        "Export přesného PNG" => ("Export exact PNG", "Exaktes PNG exportieren"),
        "Export výsledku PNG" => ("Export transformed PNG", "Transformiertes PNG exportieren"),
        "Exportovat report JSON…" => ("Export JSON report…", "JSON-Bericht exportieren…"),
        "Exportovat tiskový PNG…" => ("Export print PNG…", "Druck-PNG exportieren…"),
        "Exportovat výzkumný PNG…" => ("Export research PNG…", "Analyse-PNG exportieren…"),
        "Externí / nabíjení" => ("External / charging", "Extern / lädt"),
        "Externí napájení / nabíjení hlášeno" => (
            "External power / charging reported",
            "Externe Versorgung / Laden gemeldet",
        ),
        "Externí napájení / nabíjení nehlášeno" => (
            "External power / charging not reported",
            "Externe Versorgung / Laden nicht gemeldet",
        ),
        "FDIA profily" => ("FDIA profiles", "FDIA-Profile"),
        "FDIA · obrazové profily" => ("FDIA · image profiles", "FDIA · Bildprofile"),
        "Fialová" => ("Violet", "Violett"),
        "Film" => ("Film", "Film"),
        "Film PI (raw)" => ("Film PI (raw)", "Film PI (raw)"),
        "Film hlášen jako 0 · zkontrolujte kazetu a krycí list; tisk blokován." => (
            "Film count is 0 · check cartridge and cover sheet; printing blocked.",
            "Filmstand 0 · Kassette und Deckblatt prüfen; Druck gesperrt.",
        ),
        "Film neznámý" => ("Film unknown", "Film unbekannt"),
        "Film se změnil" => ("Film count changed", "Filmzahl hat sich geändert"),
        "Film: {} / 10" => ("Film: {} / 10", "Film: {} / 10"),
        "Filmový náhled" => ("Film preview", "Filmvorschau"),
        "Finální kontrola" => ("Final review", "Endkontrolle"),
        "Finální obrazové korekce" => {
            ("Final image corrections", "Abschließende Bildkorrekturen")
        }
        "Firmware 0100: tisk je blokován. Aktualizujte firmware oficiální aplikací." => (
            "Firmware 0100: printing is blocked. Update using the official app.",
            "Firmware 0100: Druck gesperrt. Aktualisieren Sie die Firmware mit der offiziellen App.",
        ),
        "Firmware 0100: tisk zablokován; aktualizujte firmware oficiální aplikací." => (
            "Firmware 0100: printing blocked; update with the official app.",
            "Firmware 0100: Druck gesperrt; mit offizieller App aktualisieren.",
        ),
        "Firmware a aktualizace" => ("Firmware and updates", "Firmware und Updates"),
        "Firmware a aplikace" => ("Firmware and applications", "Firmware und Anwendungen"),
        "Firmware {} · Celkem vytištěno {}" => (
            "Firmware {} · Total printed {}",
            "Firmware {} · Insgesamt gedruckt {}",
        ),
        "Firmware {} · {} výtisků · stav {:02X?}" => (
            "Firmware {} · {} prints · status {:02X?}",
            "Firmware {} · {} Drucke · Status {:02X?}",
        ),
        "Formát exportu" => ("Export format", "Exportformat"),
        "Formát je určen tiskárnou" => (
            "Format is set by the printer",
            "Format wird vom Drucker vorgegeben",
        ),
        "Formát náhledu" => ("Preview format", "Vorschauformat"),
        "Formát podle tiskárny" => ("Printer-specific format", "Druckerformat"),
        "Formát vyžaduje serverové dekódování; nejprve se přihlaste." => (
            "Format requires server decoding; sign in first.",
            "Format benötigt Serverdekodierung; zuerst anmelden.",
        ),
        "Fotografie" => ("Photo", "Foto"),
        "Fotografie po LUT" => ("Photo after LUT", "Foto nach LUT"),
        "Fotografie před LUT" => ("Photo before LUT", "Foto vor LUT"),
        "Fotografie překračuje 64 MP." => ("Photo exceeds 64 MP.", "Foto überschreitet 64 MP."),
        "Fotografie překračuje 64 Mpx" => ("Photo exceeds 64 MP", "Foto überschreitet 64 MP"),
        "Fotografie vytištěna" => ("Photo printed", "Foto gedruckt"),
        "Fotografie →" => ("Photo →", "Foto →"),
        "Fyzický tisk" => ("Physical printing", "Physischer Druck"),
        "Fyzický tisk nelze doložit počítadly" => (
            "Physical print cannot be verified by counters",
            "Physischer Druck kann nicht anhand der Zähler bestätigt werden",
        ),
        "Graf uložených datových bloků" => (
            "Stored data block plot",
            "Diagramm gespeicherter Datenblöcke",
        ),
        "Graf: prostřední uzel druhé osy, změna třetí osy. Interpolace je nezávislá implementace, nikoli ověřený algoritmus FDIA." => {
            (
                "Plot: middle node on second axis, varying third axis. Interpolation is independent, not a verified FDIA algorithm.",
                "Grafik: mittlerer Knoten der zweiten Achse, variable dritte Achse. Interpolation unabhängig, kein geprüfter FDIA-Algorithmus.",
            )
        }
        "HEIC/HEIF se nepodařilo nativně dekódovat. Převeďte na PNG/JPEG." => (
            "HEIC/HEIF could not be decoded natively. Convert to PNG/JPEG.",
            "HEIC/HEIF konnte nicht nativ decodiert werden. In PNG/JPEG konvertieren.",
        ),
        "HTTP bez TLS. Token a fotografie mohou být v síti odposlechnuty. Pouze důvěryhodná síť; nevystavovat do internetu." => {
            (
                "HTTP without TLS. Tokens and photos can be intercepted. Trusted networks only; do not expose to the internet.",
                "HTTP ohne TLS. Token und Fotos können abgefangen werden. Nur vertrauenswürdige Netze; nicht im Internet freigeben.",
            )
        }
        "Histogram RGB · upravený výřez" => (
            "RGB histogram · adjusted crop",
            "RGB-Histogramm · bearbeiteter Ausschnitt",
        ),
        "Histogram barev" => ("Color histogram", "Farbhistogramm"),
        "Historie" => ("History", "Verlauf"),
        "Historie tisku" => ("Print history", "Druckverlauf"),
        "Historie úprav" => ("Edit history", "Bearbeitungsverlauf"),
        "Hledat" => ("Search", "Suchen"),
        "Hodnoty přímo z YAML. Pomlčka = klíč není přítomen. Nejde o nastavení aktuálního tiskového jobu." => {
            (
                "Values directly from YAML. Dash = missing key. Not settings of the current print job.",
                "Werte direkt aus YAML. Strich = Schlüssel fehlt. Keine Einstellungen des aktuellen Druckauftrags.",
            )
        }
        "Hotovo" => ("Done", "Fertig"),
        "INSTAX Studio · historie a nastavení" => (
            "INSTAX Studio · history and settings",
            "INSTAX Studio · Verlauf und Einstellungen",
        ),
        "INSTAX Studio · klientská aplikace · 1.13.0" => (
            "INSTAX Studio · client-side app · 1.12.4",
            "INSTAX Studio · Client-App · 1.12.4",
        ),
        "Identita zatím nepotvrzena" => (
            "Identity not confirmed yet",
            "Identität noch nicht bestätigt",
        ),
        "Ilustrace modelu" => ("Model illustration", "Modellillustration"),
        "Import JSON" => ("Import JSON", "JSON importieren"),
        "Informace o hardwaru" => ("Hardware information", "Hardwareinformationen"),
        "Instax Desktop – Potvrzení" => (
            "Instax Desktop – Confirmation",
            "Instax Desktop – Bestätigung",
        ),
        "Intenzita transformace" => ("Transformation strength", "Transformationsstärke"),
        "Interní model" => ("Internal model", "Internes Modell"),
        "Inventář" => ("Inventory", "Inventar"),
        "Inventář balíčků (včetně INSTAX-NEW-MODELS.zip), SHA-256, referenční shody, kandidátní firmware položky a URL v DEX. Neznámé soubory se nespouštějí; žádný zápis do zařízení." => {
            (
                "Package inventory (including INSTAX-NEW-MODELS.zip), SHA-256, reference matches, firmware candidates and DEX URLs. No execution of unknown files or device writes.",
                "Paketinventar (inkl. INSTAX-NEW-MODELS.zip), SHA-256, Referenztreffer, Firmware-Kandidaten und DEX-URLs. Keine Ausführung unbekannter Dateien, keine Geräteschreibzugriffe.",
            )
        }
        "JPEG enkodér nedostupný" => ("JPEG encoder unavailable", "JPEG-Encoder nicht verfügbar"),
        "JPEG nelze komprimovat do" => (
            "JPEG cannot be compressed to",
            "JPEG kann nicht komprimiert werden auf",
        ),
        "JPEG nepodporován – tisk zakázán" => (
            "JPEG unsupported – printing disabled",
            "JPEG nicht unterstützt – Druck gesperrt",
        ),
        "JPEG připraven" => ("JPEG ready", "JPEG bereit"),
        "JPEG worker byl ukončen" => ("JPEG worker stopped", "JPEG-Worker beendet"),
        "JPEG · neověřeno" => ("JPEG · unverified", "JPEG · nicht verifiziert"),
        "JPEG · velikost a ztráta kvality" => (
            "JPEG · size and quality loss",
            "JPEG · Größe und Qualitätsverlust",
        ),
        "Jas" => ("Brightness", "Helligkeit"),
        "Jazyk" => ("Language", "Sprache"),
        "Jazyk Windows" => ("Windows language", "Windows-Sprache"),
        "Jazyk rozhraní" => ("Interface language", "Sprache der Oberfläche"),
        "Jazyk se při automatické volbě řídí preferovanými jazyky prohlížeče." => (
            "Automatic mode follows your browser’s preferred languages.",
            "Der automatische Modus folgt den bevorzugten Sprachen des Browsers.",
        ),
        "Je vyžadována délka Content-Length" => {
            ("Content-Length required", "Content-Length erforderlich")
        }
        "Jeden pokus po ztrátě spojení; může přerušit přístup k internetu. Nikdy během tisku." => {
            (
                "One attempt after connection loss; may interrupt internet. Never during printing.",
                "Ein Versuch nach Verbindungsverlust; Internet kann unterbrochen werden. Nie während des Drucks.",
            )
        }
        "Jeden potvrzený tisk, jeden film. Žádné automatické opakování." => (
            "One confirmed print, one film sheet. No automatic retries.",
            "Ein bestätigter Druck, ein Filmblatt. Keine automatische Wiederholung.",
        ),
        "Jemná automatika" => ("Gentle auto", "Sanfte Automatik"),
        "Jemné rozostření" => ("Soft focus", "Weichzeichnung"),
        "Jemný film" => ("Soft film", "Sanfter Film"),
        "Jemný portrét" => ("Soft portrait", "Sanftes Porträt"),
        "Jiný poměr stran změní výřez podle jeho aktuální pozice." => (
            "A different aspect ratio changes the crop according to its current position.",
            "Ein anderes Seitenverhältnis ändert den Ausschnitt entsprechend seiner aktuellen Position.",
        ),
        "KROK 01 / 03" => ("STEP 01 / 03", "SCHRITT 01 / 03"),
        "KROK 02 / 03" => ("STEP 02 / 03", "SCHRITT 02 / 03"),
        "KROK 03 / 03" => ("STEP 03 / 03", "SCHRITT 03 / 03"),
        "Kino" => ("Cinema", "Kino"),
        "Kompatibilní GATT fragmenty 20 B (pomalejší; při výpadcích)" => (
            "Compatible 20 B GATT fragments (slower; for connection issues)",
            "Kompatible 20-B-GATT-Fragmente (langsamer; bei Aussetzern)",
        ),
        "Kontrast" => ("Contrast", "Kontrast"),
        "Kontrola lokálního balíčku SHARE" => {
            ("Check local SHARE package", "Lokales SHARE-Paket prüfen")
        }
        "Kontrola tisku →" => ("Review print →", "Druck prüfen →"),
        "Kontrola tiskárny" => ("Checking printer", "Drucker wird geprüft"),
        "Kontrola výřezu před tiskem" => {
            ("Crop review before printing", "Ausschnittprüfung vor Druck")
        }
        "Kopírovat" => ("Copy", "Kopieren"),
        "Kopírovat API token" => ("Copy API token", "API-Token kopieren"),
        "Kopírovat URL" => ("Copy URL", "URL kopieren"),
        "Kopírovat diagnostiku" => ("Copy diagnostics", "Diagnose kopieren"),
        "Kopírovat metadata JSON" => ("Copy JSON metadata", "JSON-Metadaten kopieren"),
        "Kopírovat výsledek" => ("Copy result", "Ergebnis kopieren"),
        "Kopírovat výzkumný report" => ("Copy research report", "Analysebericht kopieren"),
        "Kopírovat vše" => ("Copy all", "Alles kopieren"),
        "Korekce" => ("Adjustments", "Korrekturen"),
        "Kryt" => ("Cover", "Abdeckung"),
        "Kóduji a dekóduji JPEG v paměti…" => (
            "Encoding and decoding JPEG in memory…",
            "JPEG wird im Speicher kodiert und dekodiert…",
        ),
        "LAN: http://IP-adresa-počítače:{}/ (případně povolit Windows Firewall)" => (
            "LAN: http://computer-IP-address:{}/ (allow Windows Firewall if needed)",
            "LAN: http://Computer-IP-Adresse:{}/ (ggf. Windows-Firewall freigeben)",
        ),
        "LUT nebyla načtena." => (
            "LUT could not be loaded.",
            "LUT konnte nicht geladen werden.",
        ),
        "LUT nenačtena" => ("LUT not loaded", "LUT nicht geladen"),
        "LUT ověřena · 64 MiB v RAM" => (
            "LUT verified · 64 MiB in RAM",
            "LUT geprüft · 64 MiB im RAM",
        ),
        "LUT ověřena." => ("LUT verified.", "LUT verifiziert."),
        "LUT v ZIP nenalezena." => ("LUT not found in ZIP.", "LUT im ZIP nicht gefunden."),
        "Limit JPEG" => ("JPEG limit", "JPEG-Limit"),
        "Limit hlášený tiskárnou" => ("Printer-reported limit", "Gemeldetes Druckerlimit"),
        "Link (neznámý)" => ("Link (unknown)", "Link (unbekannt)"),
        "Link COM · blok" => ("Link COM · block", "Link COM · Block"),
        "Link COM · test potvrzen" => ("Link COM · test confirmed", "Link COM · Test bestätigt"),
        "Link USB diagnostika dokončena" => (
            "Link USB diagnostics finished",
            "Link USB-Diagnose abgeschlossen",
        ),
        "Link WIDE: FW 0100 – aktualizujte firmware v oficiální aplikaci před tiskem (hlášená chyba BLE bufferu)." => {
            (
                "Link WIDE: FW 0100 – update firmware in the official app before printing (reported BLE buffer issue).",
                "Link WIDE: FW 0100 – Firmware vor dem Druck in der offiziellen App aktualisieren (gemeldeter BLE-Pufferfehler).",
            )
        }
        "Link diagnostika selhala" => ("Link diagnostics failed", "Link-Diagnose fehlgeschlagen"),
        "Link dotaz odmítnut:" => ("Link query rejected:", "Link-Abfrage abgelehnt:"),
        "Link délka TX" => ("Link TX length", "Link-TX-Länge"),
        "Link relace není dostupná" => {
            ("Link session unavailable", "Link-Sitzung nicht verfügbar")
        }
        "Link · RGB test (257 bloků)" => (
            "Link · RGB test (257 blocks)",
            "Link · RGB-Test (257 Blöcke)",
        ),
        "Link · USB BE" => ("Link · USB BE", "Link · USB BE"),
        "Link · USB diagnostika" => ("Link · USB diagnostics", "Link · USB-Diagnose"),
        "Link: surové hodnoty, jednotky dosud neověřeny; pouze čtení." => (
            "Link: raw values, units not verified; read-only.",
            "Link: Rohwerte, Einheiten nicht bestätigt; nur Lesen.",
        ),
        "Log neobsahuje fotografii, PIN ani sériová čísla." => (
            "The log contains no photo, PIN or serial numbers.",
            "Das Protokoll enthält kein Foto, keine PIN und keine Seriennummern.",
        ),
        "Logický rastr před převodem na tisková data." => (
            "Logical image before conversion to print data.",
            "Logisches Bild vor Umwandlung in Druckdaten.",
        ),
        "Lokální Instax Desktop · HTTP v LAN není šifrované" => (
            "Local Instax Desktop · LAN HTTP is unencrypted",
            "Lokaler Instax Desktop · HTTP im LAN ist unverschlüsselt",
        ),
        "Lokální historie desktopu a webu. Přihlaste se pro zobrazení." => (
            "Local desktop and web history. Sign in to view.",
            "Lokaler Desktop- und Webverlauf. Zum Anzeigen anmelden.",
        ),
        "Lokální webserver a přístup k tiskárně." => (
            "Local web server and printer access.",
            "Lokaler Webserver und Druckerzugriff.",
        ),
        "Max. 128 MiB / fotografie. Náhled podle modelu. Jedna aktivní tisková úloha. Bez automatického opakování tisku." => {
            (
                "Max. 128 MiB per photo. Model-specific preview. One active print job. No automatic retries.",
                "Max. 128 MiB pro Foto. Modellspezifische Vorschau. Ein aktiver Druckauftrag. Keine automatische Wiederholung.",
            )
        }
        "Max. 1600 px · fotografie zůstává v prohlížeči." => (
            "Max. 1600 px · photo stays in your browser.",
            "Max. 1600 px · Foto bleibt im Browser.",
        ),
        "Max. 1600 px · offline transformace v prohlížeči." => (
            "Max. 1600 px · offline transform in browser.",
            "Max. 1600 px · Offline-Transformation im Browser.",
        ),
        "Maximální velikost FDIA archivu je 24 MiB" => (
            "Maximum FDIA archive size is 24 MiB",
            "Maximale FDIA-Archivgröße 24 MiB",
        ),
        "Maximální velikost archivu 24 MiB." => (
            "Maximum archive size 24 MiB.",
            "Maximale Archivgröße 24 MiB.",
        ),
        "Maximální velikost je 128 MiB" => ("Maximum size is 128 MiB", "Maximale Größe 128 MiB"),
        "Mechanismus" => ("Mechanism", "Mechanik"),
        "Mini LiPlay+ – postup výrobce" => (
            "Mini LiPlay+ – manufacturer instructions",
            "Mini LiPlay+ – Herstelleranleitung",
        ),
        "Mini Link 7.1.1 · LUT je součástí doložené cesty Rich. Náhled porovnává pouze digitální RGB, nikoliv skutečný film nebo celý obrazový engine." => {
            (
                "Mini Link 7.1.1 · LUT is part of the documented Rich path. Preview compares digital RGB only, not actual film or the full image engine.",
                "Mini Link 7.1.1 · LUT ist Teil des belegten Rich-Pfads. Vorschau vergleicht nur digitales RGB, nicht echten Film oder die gesamte Bildpipeline.",
            )
        }
        "Mini · formát 3 : 4" => ("Mini · format 3 : 4", "Mini · Format 3 : 4"),
        "Minimalizovat do tray" => ("Minimize to tray", "In den Infobereich minimieren"),
        "Mirror musí být 0 nebo 1" => ("Mirror must be 0 or 1", "Mirror muss 0 oder 1 sein"),
        "Model" => ("Model", "Modell"),
        "Model nebo formát fotografie nesouhlasí" => (
            "Model or photo format mismatch",
            "Modell oder Fotoformat stimmt nicht überein",
        ),
        "Model podle názvu · nepotvrzeno" => (
            "Model inferred from name · unconfirmed",
            "Modell aus Name abgeleitet · unbestätigt",
        ),
        "Model se během přípravy změnil" => (
            "Model changed during preparation",
            "Modell während Vorbereitung geändert",
        ),
        "Model tiskárny se změnil nebo formát nesouhlasí" => (
            "Printer model changed or format mismatch",
            "Druckermodell geändert oder Format stimmt nicht überein",
        ),
        "Model tiskárny se změnil nebo formát nesouhlasí; připravte nový náhled" => (
            "Printer model changed or format mismatch; prepare a new preview",
            "Druckermodell geändert oder Format stimmt nicht; neue Vorschau erstellen",
        ),
        "Modrá" => ("Blue", "Blau"),
        "Možná otevřený kryt (neověřený příznak)" => (
            "Cover may be open (unverified flag)",
            "Deckel möglicherweise offen (unbestätigtes Flag)",
        ),
        "Málo neutrálních pixelů. Beze změny." => (
            "Too few neutral pixels. No change.",
            "Zu wenige neutrale Pixel. Keine Änderung.",
        ),
        "Místní síť (LAN)" => ("Local network (LAN)", "Lokales Netzwerk (LAN)"),
        "Mřížka" => ("Grid", "Raster"),
        "Nabíjení nebo pouze napájení – nelze rozlišit" => (
            "Charging or power only – cannot distinguish",
            "Laden oder nur Stromversorgung – nicht unterscheidbar",
        ),
        "Nabíjení nehlášeno" => ("Charging not reported", "Laden nicht gemeldet"),
        "Nahradit všechny vlastní předvolby?" => (
            "Replace all custom presets?",
            "Alle eigenen Vorgaben ersetzen?",
        ),
        "Nahrajte tento jediný HTML soubor na libovolný statický HTTPS hosting a otevřete jej přímo v desktopovém Chrome nebo Edge, nikoli v iframe. Nevyžaduje žádný backend ani instalaci. Povolte přístup k tiskárně při výběru zařízení. Zavřete ostatní klienty tiskárny. Pokud váš prohlížeč podporuje file:// pro Web Serial, lze soubor otevřít také přímo z disku." => {
            (
                "Upload this single HTML file to any static HTTPS host and open it directly in desktop Chrome or Edge, not in an iframe. No backend or installation is required. Grant printer access when selecting a device. Close other printer clients. If your browser supports Web Serial on file://, you can also open the file from disk.",
                "Laden Sie diese einzelne HTML-Datei auf einen statischen HTTPS-Host und öffnen Sie sie direkt in Desktop-Chrome oder Edge, nicht in einem iframe. Kein Backend und keine Installation erforderlich. Erlauben Sie den Druckerzugriff bei der Geräteauswahl. Schließen Sie andere Drucker-Clients. Falls Web Serial über file:// unterstützt wird, können Sie die Datei auch lokal öffnen.",
            )
        }
        "Nalezen Link USB port · podrobnosti a ruční ověření níže." => (
            "Link USB port found · details and manual verification below.",
            "Link-USB-Port gefunden · Details und manuelle Prüfung unten.",
        ),
        "Nalezeno {} portů" => ("Found {} ports", "{} Ports gefunden"),
        "Napájení" => ("Power", "Stromversorgung"),
        "Napájení USB nelze měřit z prohlížeče." => (
            "USB power draw cannot be measured from the browser.",
            "USB-Stromaufnahme ist im Browser nicht messbar.",
        ),
        "Napájení tiskárny" => ("Printer power", "Drucker-Stromversorgung"),
        "Napětí baterie (raw)" => ("Battery voltage (raw)", "Batteriespannung (raw)"),
        "Např. Portrét" => ("E.g. Portrait", "Z. B. Porträt"),
        "Nastavení" => ("Settings", "Einstellungen"),
        "Nastavení Studia" => ("Studio settings", "Studio-Einstellungen"),
        "Nastavení jazyka" => ("Language settings", "Spracheinstellungen"),
        "Nastavení jazyka nelze uložit." => (
            "Language settings could not be saved.",
            "Spracheinstellungen konnten nicht gespeichert werden.",
        ),
        "Nastavení vzhledu nelze uložit." => (
            "Unable to save appearance settings.",
            "Designeinstellungen konnten nicht gespeichert werden.",
        ),
        "Nativní sériové spojení" => ("Native serial connection", "Native serielle Verbindung"),
        "Navazuji spojení s tiskárnou…" => {
            ("Connecting to printer…", "Drucker wird verbunden…")
        }
        "Načti svůj původní archiv se třemi balíky data.zip." => (
            "Load your original archive containing three data.zip packages.",
            "Originalarchiv mit drei data.zip-Paketen laden.",
        ),
        "Načtěte LUT a fotografii" => ("Load a LUT and a photo", "LUT und Foto laden"),
        "Načtěte ověřenou LUT." => ("Load the verified LUT.", "Verifizierte LUT laden."),
        "Načtěte vlastní ověřený INSTAX-ENGINE-PROFILES.zip. Rust zkontroluje SHA-256 a dekóduje data v RAM. Výzkum, nikoli kalibrovaná simulace filmu." => {
            (
                "Load your verified INSTAX-ENGINE-PROFILES.zip. Rust verifies SHA-256 and decodes data in RAM. Research, not calibrated film simulation.",
                "Eigenes geprüftes INSTAX-ENGINE-PROFILES.zip laden. Rust prüft SHA-256 und dekodiert Daten im RAM. Analyse, keine kalibrierte Filmsimulation.",
            )
        }
        "Načtěte vlastní ověřený archiv." => (
            "Load your verified archive.",
            "Eigenes geprüftes Archiv laden.",
        ),
        "Načíst INSTAX-ENGINE-PROFILES.zip…" => (
            "Load INSTAX-ENGINE-PROFILES.zip…",
            "INSTAX-ENGINE-PROFILES.zip laden…",
        ),
        "Načíst LUT (ZIP / BIN)…" => ("Load LUT (ZIP / BIN)…", "LUT laden (ZIP / BIN)…"),
        "Načíst ZIP / BIN" => ("Load ZIP / BIN", "ZIP / BIN laden"),
        "Načíst profily" => ("Load profiles", "Profile laden"),
        "Načíst schopnosti a stav" => (
            "Read capabilities and status",
            "Fähigkeiten und Status lesen",
        ),
        "Načíst časovače" => ("Read timers", "Timer lesen"),
        "Načítám fotografii…" => ("Loading photo…", "Foto wird geladen…"),
        "Načítání a kontrola SHA-256…" => (
            "Loading and checking SHA-256…",
            "Laden und SHA-256-Prüfung…",
        ),
        "Načítání fotografie…" => ("Loading photo…", "Foto wird geladen…"),
        "Načítání zrušeno" => ("Loading cancelled", "Laden abgebrochen"),
        "Ne" => ("No", "Nein"),
        "Nebo se připojte k síti INSTAX ručně. Pokud Windows hlásí ‚Bez internetu‘, zůstaňte připojeni." => {
            (
                "Or connect to INSTAX manually. If Windows reports no internet, stay connected.",
                "Alternativ manuell mit INSTAX verbinden. Bei „Kein Internet“ verbunden bleiben.",
            )
        }
        "Nebyla nalezena síť INSTAX. Zkontrolujte napájení nebo otevřete Wi-Fi Windows." => (
            "No INSTAX network found. Check power or open Windows Wi-Fi settings.",
            "Kein INSTAX-Netz gefunden. Stromversorgung prüfen oder Windows-WLAN öffnen.",
        ),
        "Nedekódovaná část" => ("Undecoded section", "Nicht dekodierter Abschnitt"),
        "Nedestruktivní úpravy" => ("Non-destructive editing", "Nichtdestruktive Bearbeitung"),
        "Nedestruktivní úpravy · přesný náhled v Rustu" => (
            "Non-destructive editing · exact Rust preview",
            "Nichtdestruktive Bearbeitung · exakte Rust-Vorschau",
        ),
        "Nedestruktivní úpravy, přesný rastr a export PNG." => (
            "Non-destructive editing, exact resolution and PNG export.",
            "Nichtdestruktive Bearbeitung, exakte Auflösung und PNG-Export.",
        ),
        "Nedostupné" => ("Unavailable", "Nicht verfügbar"),
        "Nedostupný (Web Serial)" => ("Unavailable (Web Serial)", "Nicht verfügbar (Web Serial)"),
        "Nejasný výsledek tisku" => ("Uncertain print outcome", "Unklares Druckergebnis"),
        "Nejasný výsledek tisku. Proveďte ruční kontrolu v desktopové aplikaci." => (
            "Uncertain print outcome. Check manually in desktop app.",
            "Unklares Druckergebnis. Manuell in Desktop-App prüfen.",
        ),
        "Nejprve odpojte aktivní tiskárnu" => (
            "Disconnect active printer first",
            "Aktiven Drucker zuerst trennen",
        ),
        "Nejprve ověřte spojení s tiskárnou" => (
            "Verify printer connection first",
            "Zuerst Druckerverbindung prüfen",
        ),
        "Nejprve připojte podporovanou tiskárnu" => (
            "Connect a supported printer first",
            "Zuerst einen unterstützten Drucker verbinden",
        ),
        "Nejprve připojte tiskárnu" => ("Connect printer first", "Zuerst Drucker verbinden"),
        "Nejprve připravte přesný tiskový náhled." => (
            "Prepare an exact print preview first.",
            "Zuerst eine exakte Druckvorschau vorbereiten.",
        ),
        "Nejprve vyberte fotografii" => ("Choose a photo first", "Zuerst ein Foto auswählen"),
        "Nelze ověřit úlohu #" => ("Cannot verify job #", "Auftrag nicht prüfbar #"),
        "Nelze vytvořit relaci" => (
            "Cannot create session",
            "Sitzung kann nicht erstellt werden",
        ),
        "Nenalezeno" => ("Not found", "Nicht gefunden"),
        "Neobvyklý stav filmu" => ("Unexpected film state", "Ungewöhnlicher Filmstatus"),
        "Neověřen" => ("Unverified", "Unbestätigt"),
        "Neověřeno" => ("Unverified", "Nicht verifiziert"),
        "Neověřená identita" => ("Unverified identity", "Nicht verifizierte Identität"),
        "Neověřený RGB profil" => ("Unverified RGB profile", "Ungeprüftes RGB-Profil"),
        "Neočekávaná změna počítadel" => {
            ("Unexpected counter change", "Unerwartete Zähleränderung")
        }
        "Neočekávaný BLE rámec" => ("Unexpected BLE frame", "Unerwarteter BLE-Rahmen"),
        "Neočekávaný Link DATA ACK" => {
            ("Unexpected Link DATA ACK", "Unerwartetes Link-DATA-ACK")
        }
        "Neočekávaný RX" => ("Unexpected RX", "Unerwarteter RX"),
        "Neočekávaný počet profilů" => {
            ("Unexpected profile count", "Unerwartete Profilanzahl")
        }
        "Neočekávaný počet souborů" => ("Unexpected file count", "Unerwartete Dateianzahl"),
        "Neplatná adresa tiskárny" => ("Invalid printer address", "Ungültige Druckeradresse"),
        "Neplatná cesta" => ("Invalid path", "Ungültiger Pfad"),
        "Neplatná intenzita" => ("Invalid strength", "Ungültige Stärke"),
        "Neplatná předvolba." => ("Invalid preset.", "Ungültige Vorgabe."),
        "Neplatná rotace" => ("Invalid rotation", "Ungültige Drehung"),
        "Neplatná velikost výzkumného požadavku" => (
            "Invalid research request size",
            "Ungültige Größe der Forschungsanfrage",
        ),
        "Neplatné číslo" => ("Invalid number", "Ungültige Zahl"),
        "Neplatný Link rámec" => ("Invalid Link frame", "Ungültiger Link-Rahmen"),
        "Neplatný ZIP." => ("Invalid ZIP.", "Ungültiges ZIP."),
        "Neplatný parametr" => ("Invalid parameter", "Ungültiger Parameter"),
        "Neplatný request" => ("Invalid request", "Ungültige Anfrage"),
        "Neplatný rámec / session / checksum" => (
            "Invalid frame / session / checksum",
            "Ungültiger Rahmen / Sitzung / Prüfsumme",
        ),
        "Neplatný seznam předvoleb (max. 24)." => (
            "Invalid preset list (max. 24).",
            "Ungültige Vorgabenliste (max. 24).",
        ),
        "Nepodporovaná velikost ZIP." => {
            ("Unsupported ZIP size.", "Nicht unterstützte ZIP-Größe.")
        }
        "Nepodporovaný LUT v ZIP." => {
            ("Unsupported LUT in ZIP.", "Nicht unterstützte LUT im ZIP.")
        }
        "Nepodporovaný ZIP." => ("Unsupported ZIP.", "Nicht unterstütztes ZIP."),
        "Nepodporováno" => ("Unsupported", "Nicht unterstützt"),
        "Neprobíhá" => ("Inactive", "Inaktiv"),
        "Nepřihlášeno" => ("Not signed in", "Nicht angemeldet"),
        "Nepřipojeno" => ("Disconnected", "Nicht verbunden"),
        "Nesprávná velikost LUT." => ("Incorrect LUT size.", "Falsche LUT-Größe."),
        "Nesprávný Link selector" => ("Incorrect Link selector", "Falscher Link-Selektor"),
        "Neuspávat tiskárnu i na pozadí" => (
            "Keep printer awake in background",
            "Drucker auch im Hintergrund wach halten",
        ),
        "Neuspávat tiskárnu: vypnuto" => ("Keep printer awake: off", "Drucker wach halten: aus"),
        "Neuspávat tiskárnu: zapnuto" => ("Keep printer awake: on", "Drucker wach halten: an"),
        "Neutrální" => ("Neutral", "Neutral"),
        "Neutrální vzorky" => ("Neutral samples", "Neutrale Stichproben"),
        "Neutrální vzorky: " => ("Neutral samples: ", "Neutrale Stichproben: "),
        "Nevypínejte tiskárnu ani neodpojujte transport." => (
            "Do not turn off printer or disconnect transport.",
            "Drucker nicht ausschalten und Verbindung nicht trennen.",
        ),
        "Nevysouvá" => ("Not ejecting", "Kein Auswurf"),
        "Nevyřešený tisk · nejprve zkontrolujte výtisk" => (
            "Unresolved print · check the print first",
            "Ungeklärter Druck · zuerst Ausdruck prüfen",
        ),
        "Neznámá verze souboru." => ("Unknown file version.", "Unbekannte Dateiversion."),
        "Neznámá úloha" => ("Unknown job", "Unbekannter Auftrag"),
        "Neznámé bity" => ("Unknown bits", "Unbekannte Bits"),
        "Neznámý BLE model" => ("Unknown BLE model", "Unbekanntes BLE-Modell"),
        "Neznámý endpoint" => ("Unknown endpoint", "Unbekannter Endpunkt"),
        "Neznámý model" => ("Unknown model", "Unbekanntes Modell"),
        "Neznámý parametr" => ("Unknown parameter", "Unbekannter Parameter"),
        "Nezávislé experimentální algoritmy, nikoli originální FDIA. Nula znamená vypnuto." => {
            (
                "Independent experimental algorithms, not original FDIA. Zero means off.",
                "Unabhängige experimentelle Algorithmen, nicht originales FDIA. Null bedeutet aus.",
            )
        }
        "Neúplný upload" => ("Incomplete upload", "Unvollständiger Upload"),
        "Numerické parametry DAT" => ("Numeric DAT parameters", "Numerische DAT-Parameter"),
        "Náhled" => ("Preview", "Vorschau"),
        "Náhled fotografie ve filmovém rámečku" => {
            ("Photo preview in film frame", "Fotovorschau im Filmrahmen")
        }
        "Náhled fotografie; šipky posouvají výřez" => (
            "Photo preview; arrow keys move the crop",
            "Fotovorschau; Pfeiltasten verschieben den Ausschnitt",
        ),
        "Náhled již není dostupný" => (
            "Preview no longer available",
            "Vorschau nicht mehr verfügbar",
        ),
        "Náhled připraven" => ("Preview ready", "Vorschau bereit"),
        "Náhled tiskové plochy · 46 × 62 mm" => (
            "Print area preview · 46 × 62 mm",
            "Druckflächenvorschau · 46 × 62 mm",
        ),
        "Náhled tiskové plochy · 62 × 62 mm" => (
            "Print area preview · 62 × 62 mm",
            "Druckflächenvorschau · 62 × 62 mm",
        ),
        "Náhled tiskové plochy · 99 × 62 mm" => (
            "Print area preview · 99 × 62 mm",
            "Druckflächenvorschau · 99 × 62 mm",
        ),
        "Náhled tiskového výřezu" => ("Print crop preview", "Druckausschnitt-Vorschau"),
        "Náhled tisku" => ("Print preview", "Druckvorschau"),
        "Náhled tisku →" => ("Print preview →", "Druckvorschau →"),
        "Nápověda" => ("Help", "Hilfe"),
        "Následující údaje platí pro Wi-Fi fallback." => (
            "The following settings apply to Wi-Fi fallback.",
            "Folgende Angaben gelten für WLAN-Fallback.",
        ),
        "Nástroje fotografie" => ("Photo tools", "Fotowerkzeuge"),
        "Název předvolby" => ("Preset name", "Name der Vorgabe"),
        "Obecná jemná tonální předvolba, nikoli kalibrovaný profil Fujifilm" => (
            "Generic soft tone preset, not a calibrated Fujifilm profile",
            "Allgemeine sanfte Tonvorgabe, kein kalibriertes Fujifilm-Profil",
        ),
        "Obecná tonální předvolba, nikoli kalibrovaný profil Fujifilm" => (
            "Generic tonal preset, not a calibrated Fujifilm profile",
            "Allgemeine Tonwertvorgabe, kein kalibriertes Fujifilm-Profil",
        ),
        "Obnovit" => ("Refresh", "Aktualisieren"),
        "Obnovit spojení" => ("Reconnect", "Neu verbinden"),
        "Obnovit stav" => ("Refresh status", "Status aktualisieren"),
        "Obnovit stav tiskárny" => ("Refresh printer status", "Druckerstatus aktualisieren"),
        "Obraz přenesen" => ("Image transferred", "Bild übertragen"),
        "Obrazová data" => ("Image data", "Bilddaten"),
        "Obrazové formáty" => ("Picture formats", "Bildformate"),
        "Obrazové volby" => ("Picture options", "Bildoptionen"),
        "Ochrana před uspáním: požadována" => {
            ("Keep-awake: requested", "Wachhalten: angefordert")
        }
        "Ochrana před uspáním: vypnuta" => ("Keep-awake: off", "Wachhalten: aus"),
        "Odesílám požadavek" => ("Sending request", "Anfrage wird gesendet"),
        "Odešle celý JPEG, potvrdí konec přenosu a požádá o zrušení. Neodesílá příkaz 1080 k tisku. Může přepsat předchozí obraz v tiskárně; zatím neověřeno na fyzickém BLE zařízení." => {
            (
                "Sends the full JPEG, confirms transfer end and requests cancellation. Does not send print command 1080. May overwrite the previous printer image; not yet verified on physical BLE hardware.",
                "Sendet das gesamte JPEG, bestätigt das Übertragungsende und fordert Abbruch an. Sendet keinen Druckbefehl 1080. Kann vorheriges Druckerbild überschreiben; noch nicht an BLE-Hardware geprüft.",
            )
        }
        "Odhad aplikován; lze vrátit pomocí Zpět." => (
            "Estimate applied; use Undo to revert.",
            "Schätzung angewendet; mit Rückgängig zurücksetzen.",
        ),
        "Odhad expozice" => ("Estimated exposure", "Geschätzte Belichtung"),
        "Odhad expozice: " => ("Estimated exposure: ", "Geschätzte Belichtung: "),
        "Odhad mechanismu:" => ("Estimated printing time:", "Geschätzte Druckzeit:"),
        "Odhad před použitím zvolené intenzity." => (
            "Estimate before applying the selected strength.",
            "Schätzung vor Anwendung der gewählten Stärke.",
        ),
        "Odhad z téměř neutrálních pixelů aktuálního výřezu" => (
            "Estimate from near-neutral pixels in current crop",
            "Schätzung aus nahezu neutralen Pixeln des aktuellen Ausschnitts",
        ),
        "Odhad z téměř neutrálních pixelů aktuálního výřezu. Mění pouze teplotu a odstín." => {
            (
                "Estimate from near-neutral pixels in the current crop. Changes warmth and tint only.",
                "Schätzung aus nahezu neutralen Pixeln des aktuellen Ausschnitts. Ändert nur Temperatur und Farbton.",
            )
        }
        "Odhlásit" => ("Sign out", "Abmelden"),
        "Odhlášeno" => ("Signed out", "Abgemeldet"),
        "Odkaz již není platný; otevřete web z desktopové aplikace." => (
            "Link no longer valid; open web UI from desktop app.",
            "Link nicht mehr gültig; Weboberfläche aus Desktop-App öffnen.",
        ),
        "Odkaz vypršel; otevřete web z desktopu znovu." => (
            "Link expired; reopen web UI from desktop.",
            "Link abgelaufen; Weboberfläche erneut vom Desktop öffnen.",
        ),
        "Odlišné" => ("Different", "Abweichend"),
        "Odlišné soubory" => ("Different files", "Abweichende Dateien"),
        "Odpojeno" => ("Disconnected", "Nicht verbunden"),
        "Odpojit" => ("Disconnect", "Trennen"),
        "Odpojit tiskárnu" => ("Disconnect printer", "Drucker trennen"),
        "Odstranit" => ("Remove", "Entfernen"),
        "Odstranit " => ("Remove ", "Entfernen "),
        "Odstranit všechny dokončené záznamy a náhledy?" => (
            "Remove all completed records and previews?",
            "Alle abgeschlossenen Einträge und Vorschauen löschen?",
        ),
        "Odstín" => ("Tint", "Farbton"),
        "Offline self-test" => ("Offline self-test", "Offline-Selbsttest"),
        "Offline výzkum · vlastní archiv z Collector skriptu. Bez změny tisku, bez spouštění knihoven Fujifilm." => {
            (
                "Offline research · your Collector archive. No print changes or execution of Fujifilm libraries.",
                "Offline-Analyse · eigenes Collector-Archiv. Keine Druckänderung oder Ausführung von Fujifilm-Bibliotheken.",
            )
        }
        "Oficiální Windows ovladače WIDE / WIDE 2" => (
            "Official Windows drivers for WIDE / WIDE 2",
            "Offizielle Windows-Treiber für WIDE / WIDE 2",
        ),
        "Oficiální zdroje a popisy změn" => (
            "Official sources and release notes",
            "Offizielle Quellen und Versionshinweise",
        ),
        "Operace" => ("Operation", "Vorgang"),
        "Operace nebyla potvrzena" => ("Operation unconfirmed", "Vorgang unbestätigt"),
        "Opravdu jste fyzicky zkontrolovali výtisk? Nová úloha nebude automaticky spuštěna." => {
            (
                "Have you physically checked the print? A new job will not start automatically.",
                "Haben Sie den Ausdruck physisch geprüft? Ein neuer Auftrag startet nicht automatisch.",
            )
        }
        "Oranžová" => ("Orange", "Orange"),
        "Orientace" => ("Orientation", "Ausrichtung"),
        "Orientační náhled z prohlížeče bez doostření" => (
            "Approximate browser preview without sharpening",
            "Ungefähre Browservorschau ohne Schärfung",
        ),
        "Originál" => ("Original", "Original"),
        "Osa {}" => ("Axis {}", "Achse {}"),
        "Osm rozpoznaných binárních struktur. Číselné rozložení není důkaz významu koeficientů ani originálního algoritmu." => {
            (
                "Eight recognized binary layouts. Numeric layout does not establish coefficient meanings or the original algorithm.",
                "Acht erkannte Binärstrukturen. Das Zahlenlayout belegt weder die Bedeutung der Koeffizienten noch den Originalalgorithmus.",
            )
        }
        "Ostrost" => ("Sharpness", "Schärfe"),
        "Otestovat BLE přenos bez tisku…" => (
            "Test BLE transfer without printing…",
            "BLE-Übertragung ohne Druck testen…",
        ),
        "Otevřený" => ("Open", "Offen"),
        "Otevřete web z desktopové aplikace nebo vložte API token." => (
            "Open the web UI from the desktop app or enter an API token.",
            "Weboberfläche aus der Desktop-App öffnen oder API-Token eingeben.",
        ),
        "Otevřít Instax Desktop" => ("Open Instax Desktop", "Instax Desktop öffnen"),
        "Otevřít Wi-Fi Windows ↗" => ("Open Windows Wi-Fi ↗", "Windows-WLAN öffnen ↗"),
        "Otevřít editor bez tiskárny" => (
            "Open editor without a printer",
            "Editor ohne Drucker öffnen",
        ),
        "Otevřít fotografii…" => ("Open photo…", "Foto öffnen…"),
        "Otevřít webové GUI ↗" => ("Open web GUI ↗", "Weboberfläche öffnen ↗"),
        "Otevřít zkušební fotografii…" => ("Open test photo…", "Testfoto öffnen…"),
        "Otočení o 90°" => ("90° rotation", "90°-Drehung"),
        "Otočit doleva" => ("Rotate left", "Nach links drehen"),
        "Otočit doprava" => ("Rotate right", "Nach rechts drehen"),
        "Ověřeno: min(1023, floor(max(0, v − 256) / 2)) · všech 12 288 hodnot" => (
            "Verified: min(1023, floor(max(0, v − 256) / 2)) · all 12,288 values",
            "Geprüft: min(1023, floor(max(0, v − 256) / 2)) · alle 12.288 Werte",
        ),
        "Ověřené balíky" => ("Verified packages", "Geprüfte Pakete"),
        "Ověřené výstupní převody 10→8 bitů" => (
            "Verified 10→8-bit output mappings",
            "Verifizierte 10→8-Bit-Ausgabekonvertierungen",
        ),
        "Ověření SHA-256 vyžaduje HTTPS." => (
            "SHA-256 verification requires HTTPS.",
            "SHA-256-Prüfung erfordert HTTPS.",
        ),
        "Ověření SHA-256 vyžaduje bezpečný kontext: localhost nebo HTTPS." => (
            "SHA-256 verification requires a secure context: localhost or HTTPS.",
            "SHA-256-Prüfung benötigt sicheren Kontext: localhost oder HTTPS.",
        ),
        "Ověření tiskárny" => ("Printer verification", "Druckerprüfung"),
        "Ověřit Link COM" => ("Verify Link COM", "Link COM prüfen"),
        "Ověřit USB BE" => ("Verify USB BE", "USB BE prüfen"),
        "Ověřit znovu" => ("Verify again", "Erneut prüfen"),
        "Ověřuji SHA-256 a dekóduji profily…" => (
            "Verifying SHA-256 and decoding profiles…",
            "SHA-256 wird geprüft, Profile werden dekodiert…",
        ),
        "Ověřuji SHA-256…" => ("Verifying SHA-256…", "SHA-256 wird geprüft…"),
        "Ořez" => ("Crop", "Ausschnitt"),
        "Ořez a rotace" => ("Crop and rotation", "Ausschnitt und Drehung"),
        "Ořez: 1 : 1" => ("Crop: 1 : 1", "Ausschnitt: 1 : 1"),
        "Ořez: 3 : 2" => ("Crop: 3 : 2", "Ausschnitt: 3 : 2"),
        "Ořez: 3 : 4" => ("Crop: 3 : 4", "Ausschnitt: 3 : 4"),
        "PIN tiskárny" => ("Printer PIN", "Drucker-PIN"),
        "PIN tiskárny je obvykle 1111. Pro přímé připojení použijte Wi-Fi INSTAX s DHCP; vlastní adresu zadejte jen při použití proxy nebo směrované sítě." => {
            (
                "Printer PIN is usually 1111. Use INSTAX Wi-Fi with DHCP for direct connection; enter a custom address only for a proxy or routed network.",
                "Drucker-PIN ist meist 1111. Für Direktverbindung INSTAX-WLAN mit DHCP nutzen; eigene Adresse nur bei Proxy oder geroutetem Netz eingeben.",
            )
        }
        "PNG export selhal" => ("PNG export failed", "PNG-Export fehlgeschlagen"),
        "PRF tabulky" => ("PRF tables", "PRF-Tabellen"),
        "Parametr" => ("Parameter", "Parameter"),
        "Parametr mimo rozsah" => ("Parameter out of range", "Parameter außerhalb des Bereichs"),
        "Pastel" => ("Pastel", "Pastell"),
        "Po LUT" => ("After LUT", "Nach LUT"),
        "Po připojení se zde zobrazí skutečná identita a stav zařízení." => (
            "The actual device identity and status will appear after connecting.",
            "Nach dem Verbinden erscheinen hier Geräteidentität und Status.",
        ),
        "Po připojení se zde zobrazí skutečná identita zařízení." => (
            "The actual device identity will appear after connecting.",
            "Nach dem Verbinden erscheint hier die Geräteidentität.",
        ),
        "Po připojení se zobrazí údaje z Rust backendu." => (
            "Rust backend data appears after connecting.",
            "Nach Verbindung erscheinen Daten des Rust-Backends.",
        ),
        "Po testu tiskárnu vypněte a znovu zapněte. Žádné automatické opakování." => (
            "Power-cycle the printer after the test. No automatic retries.",
            "Drucker nach dem Test aus- und wieder einschalten. Keine automatischen Wiederholungen.",
        ),
        "Po transformaci" => ("After transformation", "Nach der Transformation"),
        "Po úpravě" => ("After edits", "Nach Bearbeitung"),
        "Podle desktopové aplikace" => ("Follow desktop app", "Desktop-App folgen"),
        "Podle prohlížeče" => ("Follow browser language", "Browsersprache folgen"),
        "Podle systému" => ("System default", "Systemstandard"),
        "Podpora JPEG" => ("JPEG support", "JPEG-Unterstützung"),
        "Podporováno" => ("Supported", "Unterstützt"),
        "Pokračovat →" => ("Continue →", "Weiter →"),
        "Pokusy o tisk" => ("Print attempts", "Druckversuche"),
        "Poměr stran je uzamčený podle modelu." => (
            "Aspect ratio is locked to the model.",
            "Seitenverhältnis ist modellabhängig gesperrt.",
        ),
        "Porovnání připraveno." => ("Comparison ready.", "Vergleich bereit."),
        "Porovnání: původní barvy · tisk zůstává upravený" => (
            "Comparison: original colors · printing remains adjusted",
            "Vergleich: Originalfarben · Druck bleibt bearbeitet",
        ),
        "Port musí být 1–65535" => (
            "Port must be 1–65535",
            "Port muss zwischen 1 und 65535 liegen",
        ),
        "Port není ověřený SP-3" => (
            "Port is not a verified SP-3",
            "Anschluss ist keine geprüfte SP-3",
        ),
        "Poslední ACK B8/01 před {} s (nepotvrzuje dobu do vypnutí)" => (
            "Last B8/01 ACK {} s ago (does not confirm shutdown time)",
            "Letztes B8/01-ACK vor {} s (bestätigt keine Abschaltzeit)",
        ),
        "Poslední potvrzení prodloužení" => (
            "Last extension acknowledgment",
            "Letzte Verlängerungsbestätigung",
        ),
        "Poslední stav" => ("Last status", "Letzter Status"),
        "Poslední známý stav" => ("Last known status", "Letzter bekannter Status"),
        "Posun výřezu tažením, změna velikosti rohy nebo kolečkem." => (
            "Drag to move crop, resize using corners or wheel.",
            "Ausschnitt ziehen, Größe mit Ecken oder Mausrad ändern.",
        ),
        "Potvrdit ruční kontrolu výtisku" => (
            "Confirm manual print check",
            "Manuelle Druckkontrolle bestätigen",
        ),
        "Potvrdit tisk" => ("Confirm print", "Druck bestätigen"),
        "Potvrzen" => ("Confirmed", "Bestätigt"),
        "Pouze Mini Link 1/2. Test může vymazat předchozí obraz v tiskárně. Odešle 257 syntetických RGB bloků, ale žádný příkaz k dokončení uploadu ani tisku." => {
            (
                "Mini Link 1/2 only. The test may erase the previous image in printer memory. Sends 257 synthetic RGB blocks, but no upload-finalization or print command.",
                "Nur Mini Link 1/2. Der Test kann das vorherige Bild im Druckerspeicher löschen. Sendet 257 synthetische RGB-Blöcke, jedoch keinen Upload-Abschluss- oder Druckbefehl.",
            )
        }
        "Pouze tento počítač (doporučeno)" => (
            "This computer only (recommended)",
            "Nur dieser Computer (empfohlen)",
        ),
        "Pouze vizuální porovnání barev, výřez a tisková data zůstávají beze změny" => (
            "Visual color comparison only; crop and print data remain unchanged",
            "Nur visueller Farbvergleich; Ausschnitt und Druckdaten bleiben unverändert",
        ),
        "Pouze úlohy aktuálního webserveru. Trvalá historie je dostupná jen na tomto počítači." => {
            (
                "Current web server jobs only. Persistent history is available on this computer only.",
                "Nur Aufträge des aktuellen Webservers. Dauerhafter Verlauf nur auf diesem Computer verfügbar.",
            )
        }
        "Použít 3D profily" => ("Apply 3D profiles", "3D-Profile anwenden"),
        "Použít aktuální výřez" => ("Use current crop", "Aktuellen Ausschnitt verwenden"),
        "Použít přesný náhled z Rustu" => {
            ("Use exact Rust preview", "Exakte Rust-Vorschau verwenden")
        }
        "Použít standardní adresu SHARE" => (
            "Use default SHARE address",
            "SHARE-Standardadresse verwenden",
        ),
        "Povolit automatické přepnutí na síť INSTAX (může odpojit internet)" => (
            "Allow automatic switch to INSTAX network (may disconnect internet)",
            "Automatischen Wechsel zum INSTAX-Netz erlauben (Internet kann getrennt werden)",
        ),
        "Povolit jednorázový test syntetického obrazu (může přepsat předchozí obraz v tiskárně)" => {
            (
                "Allow one-time synthetic image test (may overwrite previous image in printer)",
                "Einmaligen synthetischen Bildtest erlauben (kann vorheriges Bild überschreiben)",
            )
        }
        "Pozastaveno" => ("Paused", "Pausiert"),
        "Pozastaveno během operace nebo do ruční kontroly výtisku." => (
            "Paused during an operation or until the print is checked manually.",
            "Während eines Vorgangs oder bis zur manuellen Druckkontrolle pausiert.",
        ),
        "Pozice transformace v originální pipeline není potvrzena." => (
            "Position of transform in original pipeline is unconfirmed.",
            "Position der Transformation in der Originalpipeline unbestätigt.",
        ),
        "Počet kopií: 1" => ("Copies: 1", "Kopien: 1"),
        "Počítadlo krycích listů" => ("Cover sheet count", "Deckblattzähler"),
        "Požadavek na tisk nebyl přijat. Připravte nový náhled po kontrole tiskárny." => (
            "Print request not accepted. Prepare a new preview after checking printer.",
            "Druckanfrage nicht angenommen. Nach Druckerprüfung neue Vorschau erstellen.",
        ),
        "Požadavek nepotvrzen:" => ("Request unconfirmed:", "Anfrage unbestätigt:"),
        "Požadavek nepotvrzen: " => ("Request unconfirmed: ", "Anfrage unbestätigt: "),
        "Preflight: film, baterie nebo mechanismus" => (
            "Preflight: film, battery or mechanism",
            "Vorprüfung: Film, Akku oder Mechanik",
        ),
        "Presety" => ("Presets", "Vorgaben"),
        "Presety mění pouze barvy. Výřez zůstává zachován." => (
            "Presets change only colors. Your crop is preserved.",
            "Presets ändern nur die Farben. Der Ausschnitt bleibt erhalten.",
        ),
        "Pro tento model není aktivní tiskový profil. Dostupná je pouze diagnostika." => (
            "Printing is not enabled for this model. Diagnostics only.",
            "Für dieses Modell ist kein Druckprofil aktiv. Nur Diagnose verfügbar.",
        ),
        "Probíhá" => ("Active", "Aktiv"),
        "Probíhá RGB transformace…" => ("Applying RGB transform…", "RGB-Transformation läuft…"),
        "Probíhá test · tisk dočasně nedostupný" => (
            "Test running · printing temporarily unavailable",
            "Test läuft · Druck vorübergehend nicht verfügbar",
        ),
        "Probíhá tisk" => ("Printing", "Druck läuft"),
        "Prodloužení B8/01" => ("B8/01 extension", "B8/01-Verlängerung"),
        "Prodloužit 0102/03 (test)" => ("Extend 0102/03 (test)", "0102/03 verlängern (Test)"),
        "Prodloužit dobu do uspání (1×)" => (
            "Extend time until sleep (once)",
            "Zeit bis zum Schlafmodus verlängern (einmal)",
        ),
        "Prodloužit dobu uspání Link WIDE jedním experimentálním příkazem?" => (
            "Extend Link WIDE sleep time with a single experimental command?",
            "Schlafzeit des Link WIDE mit einem experimentellen Befehl verlängern?",
        ),
        "Profil / datová tabulka" => ("Profile / data table", "Profil / Datentabelle"),
        "Profily Instax" => ("Instax profiles", "Instax-Profile"),
        "Profily nejsou shodné" => ("Profiles differ", "Profile unterscheiden sich"),
        "Proč není dostupná Wi-Fi?" => (
            "Why is Wi-Fi unavailable?",
            "Warum ist WLAN nicht verfügbar?",
        ),
        "První transformace" => ("First transformation", "Erste Transformation"),
        "Prázdný archiv" => ("Empty archive", "Leeres Archiv"),
        "Prázdný soubor" => ("Empty file", "Leere Datei"),
        "Průběh tisku" => ("Print progress", "Druckfortschritt"),
        "Průvodce" => ("Wizard", "Assistent"),
        "Před LUT" => ("Before LUT", "Vor LUT"),
        "Před tiskem" => ("Before printing", "Vor dem Druck"),
        "Před transformací" => ("Before transformation", "Vor der Transformation"),
        "Před úpravami" => ("Before edits", "Vor Bearbeitung"),
        "Před úpravou" => ("Before edits", "Vor Bearbeitung"),
        "Předchozí tisk nebyl potvrzen. Zkontrolujte výtisk." => (
            "Previous print was not confirmed. Check the print.",
            "Der vorherige Druck wurde nicht bestätigt. Prüfen Sie den Ausdruck.",
        ),
        "Předchozí úloha vyžaduje ruční kontrolu" => (
            "Previous job requires manual review",
            "Vorheriger Auftrag erfordert manuelle Kontrolle",
        ),
        "Předvolby" => ("Presets", "Vorgaben"),
        "Předvolby uloženy." => ("Presets saved.", "Vorgaben gespeichert."),
        "Přehled" => ("Overview", "Übersicht"),
        "Překročen limit velikosti" => ("Size limit exceeded", "Größenlimit überschritten"),
        "Přenos fotografie ·" => ("Photo transfer ·", "Fotoübertragung ·"),
        "Přenos obrazových dat" => ("Transferring image data", "Bilddaten werden übertragen"),
        "Přenos zrušen" => ("Transfer cancelled", "Übertragung abgebrochen"),
        "Přenosový test selhal, ověřte spojení ručně." => (
            "Transfer test failed; verify connection manually.",
            "Übertragungstest fehlgeschlagen; Verbindung manuell prüfen.",
        ),
        "Přepočítat transformaci" => ("Recalculate transformation", "Transformation berechnen"),
        "Přepsat předvolbu" => ("Overwrite preset", "Vorgabe überschreiben"),
        "Přepsat předvolbu " => ("Overwrite preset ", "Vorgabe überschreiben "),
        "Přesná pozice výřezu" => ("Precise crop position", "Exakte Ausschnittposition"),
        "Přesné numerické mapování; význam váhy v originální pipeline není potvrzen." => {
            (
                "Exact numerical mapping; meaning of weight in original pipeline remains unconfirmed.",
                "Exakte numerische Abbildung; Bedeutung des Gewichts in der Originalpipeline unbestätigt.",
            )
        }
        "Přesný PNG bez tiskové úlohy" => (
            "Exact PNG without a print job",
            "Exaktes PNG ohne Druckauftrag",
        ),
        "Přesný PNG připraven ke stažení." => (
            "Exact PNG ready to download.",
            "Exaktes PNG zum Download bereit.",
        ),
        "Přesný logický rastr před převodem na tisková data." => (
            "Exact logical raster before conversion to print data.",
            "Exaktes logisches Raster vor Umwandlung in Druckdaten.",
        ),
        "Přesný serverový náhled připraven. Zkontrolujte jej před tiskem." => (
            "Exact server preview ready. Check before printing.",
            "Exakte Servervorschau bereit. Vor Druck prüfen.",
        ),
        "Přesný tiskový náhled" => ("Exact print preview", "Exakte Druckvorschau"),
        "Přesný výřez" => ("Precise crop", "Exakter Ausschnitt"),
        "Přetáhněte fotografii nebo ji vyberte ze souboru." => (
            "Drop a photo or choose a file.",
            "Foto ablegen oder Datei auswählen.",
        ),
        "Přetáhněte fotografii sem" => ("Drop photo here", "Foto hier ablegen"),
        "Přetáhněte soubor sem. JPG, PNG, WebP, AVIF, BMP…" => (
            "Drop a file here. JPG, PNG, WebP, AVIF, BMP…",
            "Datei hier ablegen. JPG, PNG, WebP, AVIF, BMP…",
        ),
        "Přetáhněte výřez v originálu a měňte jeho velikost rohy, kolečkem nebo posuvníkem." => {
            (
                "Drag the crop on the original and resize using corners, wheel or slider.",
                "Ausschnitt im Original ziehen und mit Ecken, Mausrad oder Regler ändern.",
            )
        }
        "Převzít aktuální výřez" => ("Use current crop", "Aktuellen Ausschnitt übernehmen"),
        "Při nejasném výsledku zkontrolujte výtisk a odblokujte tisk v desktopové aplikaci." => {
            (
                "If the outcome is uncertain, check the print and unlock printing in the desktop app.",
                "Bei unklarem Ergebnis Ausdruck prüfen und Druck in der Desktop-App freigeben.",
            )
        }
        "Přiblížení" => ("Zoom", "Zoom"),
        "Přihlaste se k Instax Desktopu." => {
            ("Sign in to Instax Desktop.", "Bei Instax Desktop anmelden.")
        }
        "Přihlaste se pro zobrazení historie." => (
            "Sign in to view history.",
            "Zum Anzeigen des Verlaufs anmelden.",
        ),
        "Přihlášení k serveru je nutné." => {
            ("Server sign-in required.", "Serveranmeldung erforderlich.")
        }
        "Připojeno" => ("Connected", "Verbunden"),
        "Připojeno, tisk není připraven. Může jít o diagnostický model nebo stav tiskárny." => {
            (
                "Connected, not ready to print. May be a diagnostics-only model or printer state.",
                "Verbunden, nicht druckbereit. Möglicherweise Diagnosemodell oder Druckerstatus.",
            )
        }
        "Připojení" => ("Connection", "Verbindung"),
        "Připojení k Instax Desktop" => {
            ("Connect to Instax Desktop", "Mit Instax Desktop verbinden")
        }
        "Připojení tiskárny" => ("Printer connection", "Druckerverbindung"),
        "Připojení, IP, PIN a keep-alive spravujte v desktopové aplikaci. Web zobrazuje její skutečný stav; nepotřebuje přístup k Web Serial ani Web Bluetooth." => {
            (
                "Manage connection, IP, PIN and keep-alive in the desktop app. The web UI shows its actual state; no Web Serial or Web Bluetooth needed.",
                "Verbindung, IP, PIN und Wachhalten in der Desktop-App verwalten. Weboberfläche zeigt den tatsächlichen Status; kein Web Serial oder Web Bluetooth erforderlich.",
            )
        }
        "Připojit" => ("Connect", "Verbinden"),
        "Připojit Wi-Fi" => ("Connect Wi-Fi", "WLAN verbinden"),
        "Připojit autorizovanou SP-3 · 04CB:5015" => (
            "Connect authorized SP-3 · 04CB:5015",
            "Autorisierte SP-3 verbinden · 04CB:5015",
        ),
        "Připojit autorizovanou tiskárnu" => (
            "Connect authorized printer",
            "Autorisierte Drucker verbinden",
        ),
        "Připojit tiskárnu" => ("Connect printer", "Drucker verbinden"),
        "Připojit tiskárnu přes USB" => ("Connect printer via USB", "Drucker per USB verbinden"),
        "Připojte přes Windows" => ("Connect via Windows", "Über Windows verbinden"),
        "Připojte tiskárnu" => ("Connect your printer", "Drucker verbinden"),
        "Připojte tiskárnu pro zjištění dostupných funkcí." => (
            "Connect a printer to discover available features.",
            "Verbinden Sie einen Drucker, um verfügbare Funktionen zu ermitteln.",
        ),
        "Připojte tiskárnu pro zobrazení verze" => (
            "Connect printer to show version",
            "Drucker verbinden, um Version anzuzeigen",
        ),
        "Připojuji Wi-Fi {} a ověřuji SP-3…" => (
            "Connecting Wi-Fi {} and verifying SP-3…",
            "WLAN {} wird verbunden, SP-3 wird geprüft…",
        ),
        "Připravena" => ("Ready", "Bereit"),
        "Připraveno" => ("Ready", "Bereit"),
        "Připraveno k nevratnému kroku" => (
            "Ready for irreversible step",
            "Bereit für unwiderruflichen Schritt",
        ),
        "Připraveno k tisku" => ("Ready to print", "Druckbereit"),
        "Připraveno ke kontrole" => ("Ready for review", "Bereit zur Kontrolle"),
        "Připraveno ke kontrole." => ("Ready for review.", "Bereit zur Kontrolle."),
        "Připravit přesný náhled" => ("Prepare exact preview", "Exakte Vorschau vorbereiten"),
        "Připravte náhled." => ("Prepare a preview.", "Vorschau vorbereiten."),
        "Přizpůsobení motivu a jazyka rozhraní." => (
            "Customize the theme and interface language.",
            "Design und Oberflächensprache anpassen.",
        ),
        "Přizpůsobit" => ("Fit", "Einpassen"),
        "Příkaz" => ("Command", "Befehl"),
        "Příliš velký RX chunk" => ("RX chunk too large", "RX-Block zu groß"),
        "Přímá aktualizace z Instax Desktop není ověřená. Pro zápis používejte postup výrobce. Aplikace sama firmware nezapisuje." => {
            (
                "Direct updates from Instax Desktop are unverified. Follow the manufacturer's update procedure. The app does not write firmware.",
                "Direkte Updates aus Instax Desktop sind nicht geprüft. Herstellerverfahren verwenden. Die App schreibt keine Firmware.",
            )
        }
        "Příprava JPEG" => ("Preparing JPEG", "JPEG wird vorbereitet"),
        "Příprava náhledu selhala:" => {
            ("Preview preparation failed:", "Vorschau fehlgeschlagen:")
        }
        "Příprava náhledu selhala: " => {
            ("Preview preparation failed: ", "Vorschau fehlgeschlagen: ")
        }
        "Příprava obrazových dat…" => {
            ("Preparing image data…", "Bilddaten werden vorbereitet…")
        }
        "Příprava tisku" => ("Preparing print", "Druckvorbereitung"),
        "Příprava tiskárny" => ("Preparing printer", "Drucker wird vorbereitet"),
        "Přístup k serveru" => ("Server access", "Serverzugriff"),
        "Přístup také z telefonu a jiného počítače." => (
            "Access from phones and other computers too.",
            "Auch Zugriff von Telefonen und anderen Computern.",
        ),
        "Přístup z prohlížeče a skriptů na tomto PC." => (
            "Access from browsers and scripts on this PC.",
            "Zugriff aus Browsern und Skripten auf diesem PC.",
        ),
        "RGB histogram · upravený výřez" => (
            "RGB histogram · adjusted crop",
            "RGB-Histogramm · bearbeiteter Ausschnitt",
        ),
        "RGB test dokončen – film a počítadlo beze změny" => (
            "RGB test finished – film and counter unchanged",
            "RGB-Test abgeschlossen – Film und Zähler unverändert",
        ),
        "RGB transformace Mini Link 7.1.1, staticky doložená ve větvi Rich. Nejde o fyzický filmový proof. Tisková data se nemění." => {
            (
                "Mini Link 7.1.1 RGB transform, statically evidenced in the Rich path. Not a physical film proof. Print data remains unchanged.",
                "Mini Link 7.1.1 RGB-Transformation, statisch im Rich-Pfad belegt. Kein physischer Filmproof. Druckdaten bleiben unverändert.",
            )
        }
        "RX délka" => ("RX length", "RX-Länge"),
        "RX hlavička" => ("RX header", "RX-Header"),
        "Rastr" => ("Resolution", "Auflösung"),
        "Redukce šumu" => ("Noise reduction", "Rauschminderung"),
        "Reset barev" => ("Reset colors", "Farben zurücksetzen"),
        "Reset finálních korekcí" => (
            "Reset final corrections",
            "Abschließende Korrekturen zurücksetzen",
        ),
        "Reset korekcí" => ("Reset corrections", "Korrekturen zurücksetzen"),
        "Reset výřezu" => ("Reset crop", "Ausschnitt zurücksetzen"),
        "Reset vše" => ("Reset all", "Alles zurücksetzen"),
        "Resetovat ořez" => ("Reset crop", "Ausschnitt zurücksetzen"),
        "Retro" => ("Vintage", "Vintage"),
        "Rezervace tiskárny" => ("Reserving printer", "Drucker reservieren"),
        "Režim" => ("Mode", "Modus"),
        "Rich · pouze 3D LUT" => ("Rich · 3D LUT only", "Rich · nur 3D LUT"),
        "Rotace musí být 0, 90, 180 nebo 270" => (
            "Rotation must be 0, 90, 180 or 270",
            "Drehung muss 0, 90, 180 oder 270 sein",
        ),
        "Rozlišení převzatého výřezu:" => (
            "Imported crop resolution:",
            "Auflösung des übernommenen Ausschnitts:",
        ),
        "Rozpočet JPEG:" => ("JPEG budget:", "JPEG-Budget:"),
        "Rozsah grafu 0–{} · červená/zelená/modrá označují bloky 1/2/3" => (
            "Plot range 0–{} · red/green/blue denote blocks 1/2/3",
            "Diagrammbereich 0–{} · Rot/Grün/Blau markieren Blöcke 1/2/3",
        ),
        "Rozumím · odblokovat nový tisk" => (
            "I understand · unlock new print",
            "Verstanden · neuen Druck freigeben",
        ),
        "Rust ověřuje integritu a dekóduje data…" => (
            "Rust checking integrity and decoding data…",
            "Rust prüft Integrität und dekodiert Daten…",
        ),
        "Ruční kontrola potvrzena. Připojte tiskárnu znovu." => (
            "Manual check confirmed. Reconnect the printer.",
            "Manuelle Kontrolle bestätigt. Verbinden Sie den Drucker erneut.",
        ),
        "Ruční kontrola výtisku" => ("Manual print check", "Manuelle Druckkontrolle"),
        "Rušení po potvrzení aktuálního bloku…" => (
            "Cancelling after current block is acknowledged…",
            "Abbruch nach Bestätigung des aktuellen Blocks…",
        ),
        "Růžová" => ("Pink", "Rosa"),
        "SHA-256 balíků ověřeno." => {
            ("Package SHA-256 verified.", "SHA-256 der Pakete geprüft.")
        }
        "SHA-256 neodpovídá ověřené LUT." => (
            "SHA-256 does not match the verified LUT.",
            "SHA-256 stimmt nicht mit der verifizierten LUT überein.",
        ),
        "SHA-256 ověřeno" => ("SHA-256 verified", "SHA-256 verifiziert"),
        "SHARE: C4 a B8/01. Link WIDE: 0102/03 je jednorázový experiment, bez změny uložených nastavení a bez automatického opakování. ACK neprokazuje skutečný čas do vypnutí." => {
            (
                "SHARE: C4 and B8/01. Link WIDE: 0102/03 is a one-shot experiment, without changing saved settings or automatic retries. ACK does not prove actual shutdown time.",
                "SHARE: C4 und B8/01. Link WIDE: 0102/03 ist ein einmaliger Versuch ohne Änderung gespeicherter Einstellungen oder automatische Wiederholung. ACK belegt keine tatsächliche Abschaltzeit.",
            )
        }
        "SP-1 · pouze diagnostika; tisk zatím není podporovaný." => (
            "SP-1 · diagnostics only; printing not supported yet.",
            "SP-1 · nur Diagnose; Druck noch nicht unterstützt.",
        ),
        "SP-2 · experimentální Wi-Fi tisk; fyzicky neověřený. Použijte nejprve jeden zkušební film." => {
            (
                "SP-2 · experimental Wi-Fi printing; not physically verified. Use one test film first.",
                "SP-2 · experimenteller WLAN-Druck; nicht am Gerät geprüft. Zuerst ein Testbild verwenden.",
            )
        }
        "SP-3 připojena přes USB (04CB:5015)." => (
            "SP-3 connected via USB (04CB:5015).",
            "SP-3 per USB verbunden (04CB:5015).",
        ),
        "SP-3 · jiný FW (neověřeno)" => (
            "SP-3 · other FW (unverified)",
            "SP-3 · andere FW (nicht geprüft)",
        ),
        "Schopnosti tiskárny" => ("Printer capabilities", "Druckerfähigkeiten"),
        "Schránka" => ("Clipboard", "Zwischenablage"),
        "Schránka nedostupná; použijte export" => (
            "Clipboard unavailable; use export",
            "Zwischenablage nicht verfügbar; Export verwenden",
        ),
        "Schránka není dostupná v tomto kontextu. Použijte Ctrl+V nebo soubor." => (
            "Clipboard unavailable in this context. Use Ctrl+V or a file.",
            "Zwischenablage in diesem Kontext nicht verfügbar. Strg+V oder Datei verwenden.",
        ),
        "Schránka neobsahuje fotografii." => (
            "Clipboard contains no photo.",
            "Zwischenablage enthält kein Foto.",
        ),
        "Schránka neobsahuje obrázek" => (
            "Clipboard contains no image",
            "Zwischenablage enthält kein Bild",
        ),
        "Screen Wake Lock během tisku" => (
            "Screen Wake Lock while printing",
            "Screen Wake Lock beim Drucken",
        ),
        "Secure context" => ("Secure context", "Sicherer Kontext"),
        "Sedm rozpoznaných binárních struktur. Číselné rozložení není důkaz významu koeficientů ani originálního algoritmu." => {
            (
                "Seven recognized binary layouts. Numeric layout does not establish coefficient meanings or the original algorithm.",
                "Sieben erkannte Binärstrukturen. Zahlenlayout belegt weder Koeffizientenbedeutung noch Originalalgorithmus.",
            )
        }
        "Sekce FFPF" => ("FFPF sections", "FFPF-Abschnitte"),
        "Selhalo" => ("Failed", "Fehlgeschlagen"),
        "Server byl restartován. Před dalším tiskem zkontrolujte poslední výtisk ručně." => {
            (
                "Server restarted. Manually check the last print before printing again.",
                "Server neu gestartet. Letzten Ausdruck vor weiterem Druck manuell prüfen.",
            )
        }
        "Server byl restartován. Zkontrolujte poslední výtisk ručně; původní ID již nelze ověřit." => {
            (
                "Server restarted. Check last print manually; original ID cannot be verified.",
                "Server neu gestartet. Letzten Ausdruck manuell prüfen; ursprüngliche ID nicht mehr prüfbar.",
            )
        }
        "Server není dostupný" => ("Server unavailable", "Server nicht verfügbar"),
        "Server připravuje přesný náhled…" => (
            "Server preparing exact preview…",
            "Server bereitet exakte Vorschau vor…",
        ),
        "Server se vypíná" => ("Server shutting down", "Server wird beendet"),
        "Servisní USB diagnostika dokončena" => (
            "Service USB diagnostics finished",
            "USB-Servicediagnose abgeschlossen",
        ),
        "Servisní USB diagnostika řady Link" => (
            "Link series USB service diagnostics",
            "USB-Servicediagnose der Link-Serie",
        ),
        "Servisní USB test ukončen. Vypněte a zapněte tiskárnu." => (
            "Service USB test ended. Power-cycle the printer.",
            "USB-Servicetest beendet. Drucker aus- und wieder einschalten.",
        ),
        "Setup12_10: přesná shoda všech 24 576 hodnot" => (
            "Setup12_10: exact match of all 24,576 values",
            "Setup12_10: exakte Übereinstimmung aller 24.576 Werte",
        ),
        "Seznam Bluetooth zařízení není dostupný. Použijte ruční výběr." => (
            "Bluetooth device list unavailable. Use manual selection.",
            "Bluetooth-Geräteliste nicht verfügbar. Manuell auswählen.",
        ),
        "Shoda" => ("Match", "Übereinstimmung"),
        "Shoda profilů mezi APK neprokazuje, že všechny tiskárny používají stejné algoritmy nebo výběr profilů." => {
            (
                "Matching profiles across APKs do not prove all printers use the same algorithms or profile selection.",
                "Übereinstimmende APK-Profile belegen keine gleichen Algorithmen oder Profilauswahl bei allen Druckern.",
            )
        }
        "Shoda všech hodnot AWB tabulky" => (
            "All AWB table values match",
            "Alle AWB-Tabellenwerte stimmen überein",
        ),
        "Skrýt" => ("Hide", "Ausblenden"),
        "Skrýt do tray" => ("Hide to tray", "In Infobereich ausblenden"),
        "Soubor předvoleb je příliš velký." => {
            ("Preset file too large.", "Vorgabendatei zu groß.")
        }
        "Soubor překračuje 128 MiB" => ("File exceeds 128 MiB", "Datei überschreitet 128 MiB"),
        "Soubor překračuje 128 MiB." => ("File exceeds 128 MiB.", "Datei überschreitet 128 MiB."),
        "Spojení nebo model tiskárny se změnil; připravte nový náhled" => (
            "Connection or printer model changed; prepare a new preview",
            "Verbindung oder Druckermodell geändert; neue Vorschau erstellen",
        ),
        "Spojení přerušeno:" => ("Connection interrupted:", "Verbindung unterbrochen:"),
        "Spojení přerušeno: {e}" => (
            "Connection interrupted: {e}",
            "Verbindung unterbrochen: {e}",
        ),
        "Spojení se změnilo; připravte nový náhled" => (
            "Connection changed; prepare a new preview",
            "Verbindung geändert; neue Vorschau erstellen",
        ),
        "Společná lokální historie · posledních 60 pokusů · bez původních fotografií." => {
            (
                "Shared local history · last 60 attempts · no original photos.",
                "Gemeinsamer lokaler Verlauf · letzte 60 Versuche · ohne Originalfotos.",
            )
        }
        "Spotřebuje se jeden film. Po odeslání tiskového příkazu už nelze zaručit zastavení mechanismu." => {
            (
                "One film sheet will be used. Once the print command is sent, stopping the mechanism cannot be guaranteed.",
                "Ein Filmblatt wird verbraucht. Nach dem Druckbefehl kann ein Anhalten des Mechanismus nicht garantiert werden.",
            )
        }
        "Spotřebuje se jeden snímek filmu. Při ztrátě spojení se tisk automaticky neopakuje." => {
            (
                "One film sheet will be used. Printing does not retry automatically if disconnected.",
                "Ein Filmblatt wird verbraucht. Bei Verbindungsverlust keine automatische Wiederholung.",
            )
        }
        "Spustit diagnostiku" => ("Run diagnostics", "Diagnose starten"),
        "Spustit test" => ("Run test", "Test starten"),
        "Spustit webserver" => ("Start web server", "Webserver starten"),
        "Spárujte INSTAX (ANDROID) ve Windows a vytvořte odchozí Bluetooth COM port, případně připojte Link USB 04CB:5019 / 501C / 0309. Vyberte pouze port patřící tiskárně. USB BOD/BO23/LINK3: ruční servisní BE diagnostika. BOD/BO23: volitelný syntetický RGB test po potvrzení 4F; LINK3 pouze čtení. Bluetooth Classic COM: JPEG test. Po USB testu tiskárnu vypněte a zapněte." => {
            (
                "Pair INSTAX (ANDROID) in Windows and create an outgoing Bluetooth COM port, or connect Link USB 04CB:5019 / 501C / 0309. Select only the printer port. USB BOD/BO23/LINK3: manual BE service diagnostics. BOD/BO23: optional synthetic RGB test after 4F confirmation; LINK3 read-only. Bluetooth Classic COM: JPEG test. Power-cycle printer after USB test.",
                "INSTAX (ANDROID) in Windows koppeln und ausgehenden Bluetooth-COM-Port erstellen oder Link USB 04CB:5019 / 501C / 0309 anschließen. Nur Druckerport wählen. USB BOD/BO23/LINK3: manuelle BE-Servicediagnose. BOD/BO23: optionaler synthetischer RGB-Test nach 4F-Bestätigung; LINK3 nur Lesen. Bluetooth Classic COM: JPEG-Test. Nach USB-Test Drucker aus- und einschalten.",
            )
        }
        "Square · formát 1 : 1" => ("Square · format 1 : 1", "Square · Format 1 : 1"),
        "Stav a spojení" => ("Status and connection", "Status und Verbindung"),
        "Stav aktualizován" => ("Status updated", "Status aktualisiert"),
        "Stav krytu není u tohoto USB profilu ověřen." => (
            "Cover status is not verified for this USB profile.",
            "Der Deckelstatus ist für dieses USB-Profil nicht verifiziert.",
        ),
        "Stav nabíjení" => ("Charging status", "Ladestatus"),
        "Stav napájení neznámý" => ("Power state unknown", "Energiestatus unbekannt"),
        "Stav pod rezervací se změnil" => (
            "Status changed while reserved",
            "Status während Reservierung geändert",
        ),
        "Stav tiskárny" => ("Printer status", "Druckerstatus"),
        "Staženo {:.1} MiB" => ("Downloaded {:.1} MiB", "Heruntergeladen {:.1} MiB"),
        "Stažení do vybraného souboru pro offline analýzu. Nejde o firmware pro SHARE/Link tiskárny. Verze jsou katalogové, nikoli živě ověřené." => {
            (
                "Download to selected file for offline analysis. Not firmware for SHARE/Link printers. Versions are catalog entries, not live verified.",
                "Download in gewählte Datei zur Offline-Analyse. Keine Firmware für SHARE/Link-Drucker. Katalogversionen, nicht live geprüft.",
            )
        }
        "Struktura dat není plně dekódována. Zobrazuji pouze metadata kontejneru." => (
            "Data layout not fully decoded. Container metadata only.",
            "Datenstruktur nicht vollständig dekodiert. Nur Container-Metadaten.",
        ),
        "Studený tón" => ("Cool tones", "Kühle Töne"),
        "Stáhnout PNG ↓" => ("Download PNG ↓", "PNG herunterladen ↓"),
        "Stáhnout…" => ("Download…", "Herunterladen…"),
        "Stíny" => ("Shadows", "Tiefen"),
        "Stíny, světla a střední tóny" => (
            "Shadows, highlights and midtones",
            "Tiefen, Lichter und Mitteltöne",
        ),
        "Střední tóny" => ("Midtones", "Mitteltöne"),
        "Svisle" => ("Vertical", "Vertikal"),
        "Svislá pozice" => ("Vertical position", "Vertikale Position"),
        "Světla" => ("Highlights", "Lichter"),
        "Světlý" => ("Light", "Hell"),
        "Systém" => ("System", "System"),
        "Systémový" => ("System", "System"),
        "Systémový akcent" => ("System accent", "Systemakzent"),
        "Sytost" => ("Saturation", "Sättigung"),
        "Síťový worker není dostupný" => (
            "Network worker unavailable",
            "Netzwerk-Worker nicht verfügbar",
        ),
        "TCP adresy, rámování, stav, latence · nejvýše 512 záznamů" => (
            "TCP addresses, framing, status, latency · up to 512 records",
            "TCP-Adressen, Rahmen, Status, Latenz · bis zu 512 Einträge",
        ),
        "TCP port" => ("TCP port", "TCP-Port"),
        "TISKOVÉ STUDIO / 01" => ("PRINT STUDIO / 01", "DRUCKSTUDIO / 01"),
        "TISKOVÉ STUDIO / 02" => ("PRINT STUDIO / 02", "DRUCKSTUDIO / 02"),
        "TISKOVÉ STUDIO / 03" => ("PRINT STUDIO / 03", "DRUCKSTUDIO / 03"),
        "TISKOVÉ ÚLOHY" => ("PRINT JOBS", "DRUCKAUFTRÄGE"),
        "Tabulka je pouze v operační paměti. Zavřením dialogu se uvolní; probíhající čtení může ještě doběhnout." => {
            (
                "The table is held only in RAM. Closing the dialog releases it; pending reads may still finish.",
                "Die Tabelle liegt nur im RAM. Beim Schließen wird sie freigegeben; laufende Lesevorgänge können noch enden.",
            )
        }
        "Tabulka neodpovídá očekávanému převodu" => (
            "Table does not match expected conversion",
            "Tabelle entspricht nicht der erwarteten Umrechnung",
        ),
        "Teplota" => ("Temperature", "Temperatur"),
        "Teplota (raw)" => ("Temperature (raw)", "Temperatur (raw)"),
        "Teplá" => ("Warm", "Warm"),
        "Test BLE přenosu…" => ("Testing BLE transfer…", "BLE-Übertragungstest…"),
        "Test JPEG bez tisku" => ("JPEG test without printing", "JPEG-Test ohne Druck"),
        "Test RGB (257 bloků)" => ("RGB test (257 blocks)", "RGB-Test (257 Blöcke)"),
        "Test obrazového přenosu" => ("Image transfer test", "Bildübertragungstest"),
        "Test přenosu nepotvrzen · tisk nebyl vyžádán" => (
            "Transfer test unconfirmed · no print requested",
            "Übertragungstest unbestätigt · kein Druck angefordert",
        ),
        "Test přenosu potvrzen · film i počítadlo beze změny" => (
            "Transfer test confirmed · film and counter unchanged",
            "Übertragungstest bestätigt · Film und Zähler unverändert",
        ),
        "Testy jsou dostupné po ověření tiskárny, mimo tisk a bez nejasného výsledku předchozího tisku." => {
            (
                "Tests require a verified printer, no active printing and no unresolved previous print.",
                "Tests erfordern einen geprüften Drucker, keinen aktiven Druck und kein ungeklärtes vorheriges Druckergebnis.",
            )
        }
        "Testy neodesílají fotografii ani příkaz k fyzickému tisku." => (
            "Tests do not send a photo or physical print command.",
            "Tests senden weder Foto noch physischen Druckbefehl.",
        ),
        "Testy protokolu" => ("Protocol tests", "Protokolltests"),
        "Tisk" => ("Print", "Druck"),
        "Tisk SHARE SP-3 · diagnostika Link" => (
            "SHARE SP-3 printing · Link diagnostics",
            "SHARE SP-3-Druck · Link-Diagnose",
        ),
        "Tisk a diagnostika řady Link" => (
            "Link series printing and diagnostics",
            "Druck und Diagnose der Link-Serie",
        ),
        "Tisk a vysouvání filmu" => ("Printing and ejecting film", "Druck und Filmauswurf"),
        "Tisk dokončen" => ("Print completed", "Druck abgeschlossen"),
        "Tisk dokončen · potvrzeno počítadlem a filmem" => (
            "Print complete · counter and film confirmed",
            "Druck abgeschlossen · Zähler und Film bestätigt",
        ),
        "Tisk nebyl spuštěn" => ("Print not started", "Druck nicht gestartet"),
        "Tisk nebyl zahájen" => ("Print not started", "Druck nicht gestartet"),
        "Tisk nedostupný" => ("Printing unavailable", "Druck nicht verfügbar"),
        "Tisk není připraven" => ("Not ready to print", "Nicht druckbereit"),
        "Tisk potvrzen" => ("Print confirmed", "Druck bestätigt"),
        "Tisk potvrzen počítadlem a filmem" => (
            "Print confirmed by counter and film",
            "Druck durch Zähler und Film bestätigt",
        ),
        "Tisk potvrzen, uvolnění selhalo" => (
            "Print confirmed, release failed",
            "Druck bestätigt, Freigabe fehlgeschlagen",
        ),
        "Tisk probíhá" => ("Printing", "Druck läuft"),
        "Tisk předán workeru" => ("Print handed to worker", "Druck an Worker übergeben"),
        "Tisk přes USB · ověřený protokol" => (
            "USB printing · verified protocol",
            "USB-Druck · geprüftes Protokoll",
        ),
        "Tisk selhal" => ("Print failed", "Druck fehlgeschlagen"),
        "Tisk z prohlížeče nebo vlastní aplikace. Originální soubor zpracuje Instax Desktop, nikoli tiskárna." => {
            (
                "Print from a browser or your own app. Instax Desktop processes the original file, not the printer.",
                "Drucken aus dem Browser oder eigener App. Instax Desktop verarbeitet die Originaldatei, nicht der Drucker.",
            )
        }
        "Tisk zahájen" => ("Print started", "Druck gestartet"),
        "Tisk zahájen · čekání na vysunutí" => (
            "Print started · waiting for ejection",
            "Druck gestartet · warte auf Auswurf",
        ),
        "Tisková úloha" => ("Print job", "Druckauftrag"),
        "Tiskové studio" => ("Print studio", "Druckstudio"),
        "Tiskový mechanismus pracuje" => ("Print mechanism active", "Druckmechanik aktiv"),
        "Tiskový náhled uložen (bez spotřeby filmu)" => (
            "Print preview saved (no film used)",
            "Druckvorschau gespeichert (kein Film verbraucht)",
        ),
        "Tiskový protokol byl fyzicky ověřen jen na FW 01.02. Jiný firmware je experimentální." => {
            (
                "The print protocol was physically verified only on FW 01.02. Other firmware is experimental.",
                "Das Druckprotokoll wurde nur mit FW 01.02 physisch geprüft. Andere Firmware ist experimentell.",
            )
        }
        "Tiskový příkaz se odesílá" => ("Sending print command", "Druckbefehl wird gesendet"),
        "Tiskový worker není dostupný" => {
            ("Print worker unavailable", "Druck-Worker nicht verfügbar")
        }
        "Tiskárna hlásí chybu mechanismu; tisk blokován." => (
            "Printer reports a mechanism fault; printing blocked.",
            "Drucker meldet Mechanikfehler; Druck gesperrt.",
        ),
        "Tiskárna nenalezena nebo neověřena." => (
            "Printer not found or not verified.",
            "Drucker nicht gefunden oder nicht geprüft.",
        ),
        "Tiskárna není ověřená" => ("Printer not verified", "Drucker nicht geprüft"),
        "Tiskárna není ověřená. Připojte ji znovu." => (
            "Printer not verified. Reconnect it.",
            "Drucker nicht geprüft. Erneut verbinden.",
        ),
        "Tiskárna není připravena" => ("Printer is not ready", "Drucker nicht bereit"),
        "Tiskárna není připravena nebo je obsazená" => (
            "Printer not ready or busy",
            "Drucker nicht bereit oder beschäftigt",
        ),
        "Tiskárna není připravena; žádný tisk nebyl zahájen" => (
            "Printer is not ready; no print started",
            "Drucker nicht bereit; kein Druck gestartet",
        ),
        "Tiskárna nepřipojena" => ("Printer disconnected", "Drucker nicht verbunden"),
        "Tiskárna oznámila neočekávanou velikost bloku" => (
            "Printer reported an unexpected block size",
            "Drucker meldet unerwartete Blockgröße",
        ),
        "Tiskárna potvrdila vypnutí" => (
            "Printer acknowledged shutdown",
            "Drucker hat Abschaltung bestätigt",
        ),
        "Tiskárna pracuje" => ("Printer busy", "Drucker beschäftigt"),
        "Tiskárna připojena" => ("Printer connected", "Drucker verbunden"),
        "Tiskárna připravena" => ("Printer ready", "Drucker bereit"),
        "Tiskárna rezervována" => ("Printer reserved", "Drucker reserviert"),
        "Tiskárnu bude nutné znovu ručně zapnout. Ochrana před uspáním se deaktivuje." => (
            "The printer must be turned on manually again. Keep-awake will be disabled.",
            "Der Drucker muss erneut manuell eingeschaltet werden. Wachhalten wird deaktiviert.",
        ),
        "Tiskárnu připojte v Instax Desktopu. Editor funguje i bez tiskárny." => (
            "Connect the printer in Instax Desktop. Editor works without printer too.",
            "Drucker in Instax Desktop verbinden. Editor funktioniert auch ohne Drucker.",
        ),
        "Tiskárny SHARE používají přímé TCP spojení, které běžná webová stránka neumožňuje. SP-3 lze tisknout přes USB, podporované modely Link přes Bluetooth." => {
            (
                "SHARE printers use direct TCP, which ordinary web pages cannot access. SP-3 supports USB printing; supported Link models use Bluetooth.",
                "SHARE-Drucker nutzen direktes TCP, auf das normale Webseiten nicht zugreifen können. SP-3 druckt per USB, unterstützte Link-Modelle per Bluetooth.",
            )
        }
        "Tmavý" => ("Dark", "Dunkel"),
        "Tonální kontrola tiskového PNG" => {
            ("Print PNG tonal check", "Tonwertkontrolle des Druck-PNG")
        }
        "Transformace fotografie" => ("Photo transformation", "Fototransformation"),
        "Transformace selhala." => ("Transform failed.", "Transformation fehlgeschlagen."),
        "Transport" => ("Connection", "Verbindung"),
        "Trasa Windows: {ip} → {addr}{hint}" => (
            "Windows route: {ip} → {addr}{hint}",
            "Windows-Route: {ip} → {addr}{hint}",
        ),
        "Trilineární odhad: {:.2}, {:.2}, {:.2}" => (
            "Trilinear estimate: {:.2}, {:.2}, {:.2}",
            "Trilineare Schätzung: {:.2}, {:.2}, {:.2}",
        ),
        "Trvalá historie je dostupná pouze na tomto počítači" => (
            "Persistent history available only on this computer",
            "Dauerhafter Verlauf nur auf diesem Computer verfügbar",
        ),
        "Trvalé úložiště není dostupné" => (
            "Persistent storage unavailable",
            "Dauerspeicher nicht verfügbar",
        ),
        "Typ baterie (raw)" => ("Battery type (raw)", "Batterietyp (raw)"),
        "Tyrkysová" => ("Teal", "Türkis"),
        "Téměř černá:" => ("Near black:", "Fast schwarz:"),
        "Téměř černá: " => ("Near black: ", "Fast schwarz: "),
        "Téměř černá: {:.1} % · téměř bílá: {:.1} %" => (
            "Near black: {:.1} % · near white: {:.1} %",
            "Fast schwarz: {:.1} % · fast weiß: {:.1} %",
        ),
        "Tóny · stíny a světla" => (
            "Tones · shadows and highlights",
            "Töne · Tiefen und Lichter",
        ),
        "USB CDC · 04CB:5015 · automatické vyhledání COM portu. PIN ani IP pro USB nejsou potřeba." => {
            (
                "USB CDC · 04CB:5015 · automatic COM port discovery. No PIN or IP needed for USB.",
                "USB CDC · 04CB:5015 · automatische COM-Port-Suche. Für USB sind PIN und IP nicht nötig.",
            )
        }
        "USB Link – experimentální diagnostika bez tisku" => (
            "USB Link – experimental diagnostics without printing",
            "USB Link – experimentelle Diagnose ohne Druck",
        ),
        "USB RGB · blok" => ("USB RGB · block", "USB RGB · Block"),
        "USB RGB · test potvrzen" => ("USB RGB · test confirmed", "USB RGB · Test bestätigt"),
        "USB diagnostic unavailable" => (
            "USB diagnostics unavailable",
            "USB-Diagnose nicht verfügbar",
        ),
        "USB inventář" => ("USB inventory", "USB-Inventar"),
        "USB model není SP-3" => ("USB model is not SP-3", "USB-Modell ist nicht SP-3"),
        "USB odběr" => ("USB current draw", "USB-Stromaufnahme"),
        "USB odpojeno" => ("USB disconnected", "USB getrennt"),
        "USB používá ověřený handshake BE. Wi-Fi používá vlastní síť SHARE, nikoli domácí adresu PC." => {
            (
                "USB uses verified BE handshake. Wi-Fi uses the SHARE network, not the home PC address.",
                "USB nutzt den geprüften BE-Handshake. WLAN nutzt das SHARE-Netz, nicht die Heim-PC-Adresse.",
            )
        }
        "USB protokol SHARE SP-3 byl fyzicky ověřen jen na FW 01.02. Jiný firmware je experimentální." => {
            (
                "The SHARE SP-3 USB protocol was physically verified only with firmware 01.02. Other firmware is experimental.",
                "Das SHARE-SP-3-USB-Protokoll wurde nur mit Firmware 01.02 am Gerät verifiziert. Andere Firmware ist experimentell.",
            )
        }
        "USB relace není dostupná" => ("USB session unavailable", "USB-Sitzung nicht verfügbar"),
        "USB relace ukončena" => ("USB session ended", "USB-Sitzung beendet"),
        "USB spojení" => ("USB connection", "USB-Verbindung"),
        "USB timeout" => ("USB timeout", "USB-Zeitüberschreitung"),
        "USB uzavřeno" => ("USB closed", "USB geschlossen"),
        "USB · jiný firmware (experimentální)" => (
            "USB · different firmware (experimental)",
            "USB · andere Firmware (experimentell)",
        ),
        "USB · pouze pasivní identifikace, bez otevření portu" => (
            "USB · passive identification only, port not opened",
            "USB · nur passive Identifizierung, Port nicht geöffnet",
        ),
        "USB · přenos" => ("USB · transfer", "USB · Übertragung"),
        "USB · rezervace tiskárny" => ("USB · reserving printer", "USB · Drucker reservieren"),
        "USB · tisk a vysouvání filmu" => (
            "USB · printing and ejecting film",
            "USB · Druck und Filmauswurf",
        ),
        "USB · tisk zahájen, čekám na film" => (
            "USB · print started, waiting for film",
            "USB · Druck gestartet, warte auf Film",
        ),
        "USB – pouze pasivní identifikace, bez otevření portu" => (
            "USB – passive identification only, port not opened",
            "USB – nur passive Identifikation, Port wird nicht geöffnet",
        ),
        "USB: více tiskáren; odpojte ostatní" => (
            "USB: multiple printers; disconnect others",
            "USB: mehrere Drucker; andere trennen",
        ),
        "Udržovat tiskárnu vzhůru" => ("Keep printer awake", "Drucker wach halten"),
        "Udržování vzhůru" => ("Keep awake", "Wachhalten"),
        "Ukládat malé náhledy (vypnutí odstraní i stávající)" => (
            "Store small previews (disabling removes existing previews)",
            "Kleine Vorschauen speichern (Deaktivieren löscht vorhandene Vorschauen)",
        ),
        "Ukládá se pouze nastavení editoru a předvolby v tomto prohlížeči. Fotografie ani API token se do nastavení neukládají." => {
            (
                "Only editor settings and presets are saved in this browser. Photos and API tokens are not saved in settings.",
                "Nur Editoreinstellungen und Vorgaben werden in diesem Browser gespeichert. Fotos und API-Token werden nicht in Einstellungen gespeichert.",
            )
        }
        "Ukončit aplikaci" => ("Quit application", "Anwendung beenden"),
        "Ukončit celou obrazovku (Esc)" => ("Exit fullscreen (Esc)", "Vollbild verlassen (Esc)"),
        "Uložené bloky u16; pořadí není potvrzené RGB" => (
            "Stored u16 blocks; order not verified as RGB",
            "Gespeicherte u16-Blöcke; Reihenfolge nicht als RGB bestätigt",
        ),
        "Uložit" => ("Save", "Speichern"),
        "Uložit TXT…" => ("Save TXT…", "TXT speichern…"),
        "Uložit diagnostiku TXT…" => ("Save diagnostics TXT…", "Diagnose als TXT speichern…"),
        "Upravte fotografii" => ("Edit your photo", "Foto bearbeiten"),
        "Uvolnit LUT" => ("Unload LUT", "LUT freigeben"),
        "Uvolnit data" => ("Unload data", "Daten freigeben"),
        "Ve frontě" => ("Queued", "In Warteschlange"),
        "Velikost RGB" => ("RGB size", "RGB-Größe"),
        "Veřejné balíčky fotoaparátů (katalog 29. 11. 2026)" => (
            "Public camera packages (catalog 29 Nov 2026)",
            "Öffentliche Kamerapakete (Katalog 29.11.2026)",
        ),
        "Vlastní algoritmy, nikoli originální FDIA. Živý výřez tyto korekce nezobrazuje." => {
            (
                "Independent algorithms, not original FDIA. Live crop does not show these corrections.",
                "Eigene Algorithmen, nicht das Original-FDIA. Der Live-Ausschnitt zeigt diese Korrekturen nicht.",
            )
        }
        "Vlastní barva" => ("Custom color", "Eigene Farbe"),
        "Vlastní předvolby" => ("Custom presets", "Eigene Vorgaben"),
        "Vlastní úpravy" => ("Custom adjustments", "Eigene Anpassungen"),
        "Vložení:" => ("Paste:", "Einfügen:"),
        "Vložit ze schránky" => ("Paste from clipboard", "Aus Zwischenablage einfügen"),
        "Vodorovná pozice" => ("Horizontal position", "Horizontale Position"),
        "Vodorovně" => ("Horizontal", "Horizontal"),
        "Vyberte formát a exportujte přesný výřez včetně finálních korekcí. Tiskárna není potřeba, pouze přihlášení k serveru." => {
            (
                "Choose a format and export the exact crop including final corrections. No printer needed, only server authentication.",
                "Format wählen und exakten Ausschnitt samt abschließenden Korrekturen exportieren. Kein Drucker erforderlich, nur Serveranmeldung.",
            )
        }
        "Vyberte fotografii" => ("Choose a photo", "Foto auswählen"),
        "Vyberte fotografii pro živé náhledy." => (
            "Choose a photo to see live previews.",
            "Wähle ein Foto für Live-Vorschauen.",
        ),
        "Vyberte konkrétní tiskárnu, pokud je v okolí více zařízení. Aktivní tiskárnu nejprve odpojte." => {
            (
                "Select a specific printer if multiple devices are nearby. Disconnect the active printer first.",
                "Bei mehreren Geräten einen Drucker auswählen. Aktiven Drucker zuerst trennen.",
            )
        }
        "Vyberte skupinu testů. Výsledky lze zkopírovat nebo uložit do TXT." => (
            "Select a test group. Results can be copied or saved as TXT.",
            "Testgruppe wählen. Ergebnisse können kopiert oder als TXT gespeichert werden.",
        ),
        "Vyberte soubor" => ("Choose a file", "Datei auswählen"),
        "Vyberte síť INSTAX, nikoli domácí Wi-Fi. Pro souběžný REST API přístup použijte Ethernet nebo druhý Wi-Fi adaptér." => {
            (
                "Select the INSTAX network, not home Wi-Fi. For concurrent REST API access use Ethernet or a second Wi-Fi adapter.",
                "INSTAX-Netz statt Heim-WLAN wählen. Für gleichzeitigen REST-API-Zugriff Ethernet oder zweiten WLAN-Adapter verwenden.",
            )
        }
        "Vyberte způsob připojení. Fotografie zůstávají v prohlížeči. Tiskárna komunikuje přímo, bez serveru." => {
            (
                "Choose a connection method. Photos stay in your browser. The printer communicates directly, without a server.",
                "Wählen Sie eine Verbindung. Fotos bleiben im Browser. Der Drucker kommuniziert direkt, ohne Server.",
            )
        }
        "Vybrat Bluetooth tiskárnu" => ("Choose Bluetooth printer", "Bluetooth-Drucker auswählen"),
        "Vybrat fotografii" => ("Choose photo", "Foto auswählen"),
        "Vyhledat Bluetooth" => ("Scan Bluetooth", "Bluetooth suchen"),
        "Vyhledat Link COM porty" => ("Find Link COM ports", "Link-COM-Ports suchen"),
        "Vyhledat autorizované USB porty" => (
            "Find authorized USB ports",
            "Autorisierte USB-Anschlüsse suchen",
        ),
        "Vyhledat tiskárny Wi-Fi" => ("Find Wi-Fi printers", "WLAN-Drucker suchen"),
        "Vymazat" => ("Clear", "Löschen"),
        "Vymazat historii…" => ("Clear history…", "Verlauf löschen…"),
        "Vyplnit" => ("Fill", "Ausfüllen"),
        "Vypnout po potvrzeném tisku" => (
            "Turn off after confirmed print",
            "Nach bestätigtem Druck ausschalten",
        ),
        "Vypnout tiskárnu" => ("Turn off printer", "Drucker ausschalten"),
        "Vypnout tiskárnu?" => ("Turn off printer?", "Drucker ausschalten?"),
        "Vypnout tiskárnu…" => ("Turn off printer…", "Drucker ausschalten…"),
        "Vypnut" => ("Off", "Aus"),
        "Vypnuto" => ("Off", "Aus"),
        "Vypnutí nebylo potvrzeno; zkontrolujte tiskárnu." => (
            "Shutdown unconfirmed; check printer.",
            "Abschaltung unbestätigt; Drucker prüfen.",
        ),
        "Vypnutí nebylo potvrzeno; zkontrolujte tiskárnu. {e}" => (
            "Shutdown unconfirmed; check printer. {e}",
            "Abschaltung unbestätigt; Drucker prüfen. {e}",
        ),
        "Vypínám tiskárnu…" => ("Turning off printer…", "Drucker wird ausgeschaltet…"),
        "Vysouvá" => ("Ejecting", "Auswurf läuft"),
        "Vysouvání filmu" => ("Ejecting film", "Film wird ausgeworfen"),
        "Vystředit" => ("Center", "Zentrieren"),
        "Vytisknout" => ("Print", "Drucken"),
        "Vytisknout 1 fotografii" => ("Print 1 photo", "1 Foto drucken"),
        "Vytisknout fotografii?" => ("Print photo?", "Foto drucken?"),
        "Vytisknout jednu fotografii?" => ("Print one photo?", "Ein Foto drucken?"),
        "Vytištěno" => ("Printed", "Gedruckt"),
        "Vzhled" => ("Appearance", "Darstellung"),
        "Vzhled a jazyk" => ("Appearance and language", "Design und Sprache"),
        "Váhové tabulky lutw: ověřený vztah 10/12 bitů (1024 dvojic)." => (
            "lutw weight tables: verified 10/12-bit relation (1024 pairs).",
            "lutw-Gewichtstabellen: geprüfter 10/12-Bit-Zusammenhang (1024 Paare).",
        ),
        "Váhové tabulky lutw: vztah nepotvrzen." => (
            "lutw weight tables: relation unconfirmed.",
            "lutw-Gewichtstabellen: Zusammenhang unbestätigt.",
        ),
        "Výchozí" => ("Default", "Standard"),
        "Výsledek nebyl potvrzen" => ("Outcome not confirmed", "Ergebnis nicht bestätigt"),
        "Výsledek není chemický proof filmu. HEIC vyžaduje nativní dekódování prohlížeče nebo konverzi." => {
            (
                "The result is not a chemical film proof. HEIC requires native browser decoding or conversion.",
                "Das Ergebnis ist kein chemischer Filmproof. HEIC erfordert native Browser-Decodierung oder Konvertierung.",
            )
        }
        "Výsledek neznámý" => ("Unknown outcome", "Unbekanntes Ergebnis"),
        "Výsledek posledního tisku není potvrzen. Zkontrolujte výtisk." => (
            "Last print outcome is unconfirmed. Check the print.",
            "Letztes Druckergebnis unbestätigt. Ausdruck prüfen.",
        ),
        "Výsledek tisku nejistý" => ("Print outcome uncertain", "Druckergebnis ungewiss"),
        "Výsledek tisku není potvrzen" => {
            ("Print outcome unconfirmed", "Druckergebnis unbestätigt")
        }
        "Výsledek výběru trasy, ne test dostupnosti TCP ani ověření SSID." => (
            "Route selection result, not a TCP reachability test or SSID verification.",
            "Ergebnis der Routenauswahl, kein TCP-Erreichbarkeitstest und keine SSID-Prüfung.",
        ),
        "Výstup se neposílá do tiskárny. 1200 × 1600 je pouze příprava obrazu, nikoliv ověřený přenos. Soubor LUT se nekopíruje na disk ani do nastavení." => {
            (
                "Output is not sent to printer. 1200 × 1600 is image preparation only, not a verified transfer. LUT is not copied to disk or settings.",
                "Ausgabe wird nicht an Drucker gesendet. 1200 × 1600 ist nur Bildvorbereitung, keine geprüfte Übertragung. LUT wird weder auf Datenträger noch in Einstellungen kopiert.",
            )
        }
        "Výstup: JPEG · Bluetooth" => ("Output: JPEG · Bluetooth", "Ausgabe: JPEG · Bluetooth"),
        "Výstup: RGB · {} B" => ("Output: RGB · {} B", "Ausgabe: RGB · {} B"),
        "Výzkum firmware / APK všech modelů" => (
            "Firmware / APK research for all models",
            "Firmware-/APK-Analyse aller Modelle",
        ),
        "Výzkum profilů není dostupný během tisku" => (
            "Profile research unavailable while printing",
            "Profilanalyse während des Drucks nicht verfügbar",
        ),
        "Výzkumná úloha skončila bez výsledku" => (
            "Research task ended without a result",
            "Analyse ohne Ergebnis beendet",
        ),
        "Výzkumný worker byl ukončen" => ("Research worker stopped", "Analyse-Worker beendet"),
        "Výřez a orientace" => ("Crop and orientation", "Ausschnitt und Ausrichtung"),
        "Výřez fotografie. Šipky posouvají výřez, plus a minus mění velikost." => (
            "Photo crop. Arrow keys move the crop, plus and minus resize.",
            "Fotoausschnitt. Pfeiltasten verschieben, Plus und Minus ändern die Größe.",
        ),
        "WIDE Evo – výběr podle instalované verze" => (
            "WIDE Evo – select by installed version",
            "WIDE Evo – nach installierter Version wählen",
        ),
        "WIDE FW 0100: komunita hlásí výpadky přenosu; zvažte oficiální aktualizaci." => (
            "WIDE FW 0100: community reports transfer dropouts; consider an official update.",
            "WIDE FW 0100: Community meldet Übertragungsaussetzer; offizielles Update erwägen.",
        ),
        "WIDE · jednorázový experiment, pouze při nečinnosti. ACK nezaručuje dobu do vypnutí." => {
            (
                "WIDE · one-shot experiment, idle only. ACK does not guarantee time to shutdown.",
                "WIDE · einmaliger Versuch, nur im Leerlauf. ACK garantiert keine Zeit bis zum Abschalten.",
            )
        }
        "WIDE časovač po prodloužení (raw)" => (
            "WIDE timer after extension (raw)",
            "WIDE-Timer nach Verlängerung (raw)",
        ),
        "WIDE: identita nebo nečinnost nepotvrzena." => (
            "WIDE: identity or idle state not confirmed.",
            "WIDE: Identität oder Leerlauf nicht bestätigt.",
        ),
        "WIDE: prodloužení potvrzeno, čas do vypnutí neověřen." => (
            "WIDE: extension acknowledged, shutdown time unverified.",
            "WIDE: Verlängerung bestätigt, Abschaltzeit nicht verifiziert.",
        ),
        "WIDE: časovač nebo prodloužení nepodporováno." => (
            "WIDE: timer or extension unsupported.",
            "WIDE: Timer oder Verlängerung nicht unterstützt.",
        ),
        "Wake Lock nedostupný" => ("Wake Lock unavailable", "Wake Lock nicht verfügbar"),
        "Wake Lock nepřekoná systémové uspání nebo omezení prohlížeče." => (
            "Wake Lock cannot override system sleep or browser restrictions.",
            "Wake Lock kann den Systemruhezustand oder Browserbeschränkungen nicht umgehen.",
        ),
        "Web API · úloha #{id} · dokončena" => (
            "Web API · job #{id} · completed",
            "Web-API · Auftrag #{id} · abgeschlossen",
        ),
        "Web API · úloha #{id} · selhala" => (
            "Web API · job #{id} · failed",
            "Web-API · Auftrag #{id} · fehlgeschlagen",
        ),
        "Web API · úloha #{id} · tisk" => (
            "Web API · job #{id} · printing",
            "Web-API · Auftrag #{id} · Druck",
        ),
        "Web API · úloha #{id} · výsledek neznámý" => (
            "Web API · job #{id} · outcome unknown",
            "Web-API · Auftrag #{id} · Ergebnis unbekannt",
        ),
        "Web API · úloha #{id} · {}" => {
            ("Web API · job #{id} · {}", "Web-API · Auftrag #{id} · {}")
        }
        "Web API: příprava tisku…" => {
            ("Web API: preparing print…", "Web-API: Druckvorbereitung…")
        }
        "Web Bluetooth vyžaduje HTTPS a podporovaný prohlížeč." => (
            "Web Bluetooth requires HTTPS and a supported browser.",
            "Web Bluetooth erfordert HTTPS und einen unterstützten Browser.",
        ),
        "Web Serial není dostupný. Otevřete stránku přes HTTPS v desktopovém Chrome/Edge." => {
            (
                "Web Serial is unavailable. Open the page over HTTPS in desktop Chrome/Edge.",
                "Web Serial ist nicht verfügbar. Öffnen Sie die Seite per HTTPS in Desktop-Chrome/Edge.",
            )
        }
        "Web Studio používá nativní spojení a tiskový worker Instax Desktopu." => (
            "Web Studio uses Instax Desktop's native connection and print worker.",
            "Web Studio nutzt die native Verbindung und den Druck-Worker von Instax Desktop.",
        ),
        "Web a REST API" => ("Web and REST API", "Web und REST-API"),
        "Webové rozhraní / REST API" => ("Web interface / REST API", "Weboberfläche / REST-API"),
        "Webové rozhraní a REST API" => {
            ("Web interface and REST API", "Weboberfläche und REST-API")
        }
        "Wi-Fi přeskočena: neplatná adresa nebo PIN" => (
            "Wi-Fi skipped: invalid address or PIN",
            "WLAN übersprungen: ungültige Adresse oder PIN",
        ),
        "Wi-Fi připojení" => ("Wi-Fi connection", "WLAN-Verbindung"),
        "Wide · formát 3 : 2" => ("Wide · format 3 : 2", "Wide · Format 3 : 2"),
        "Windows nezvolil trasu k {addr}: {e}" => (
            "Windows did not select a route to {addr}: {e}",
            "Windows hat keine Route zu {addr} gewählt: {e}",
        ),
        "Worker není dostupný" => ("Worker unavailable", "Worker nicht verfügbar"),
        "Worker profilů byl ukončen" => ("Profile worker stopped", "Profil-Worker beendet"),
        "YAML konfigurace" => ("YAML configuration", "YAML-Konfiguration"),
        "YAML parametry" => ("YAML parameters", "YAML-Parameter"),
        "ZIP dekomprese není dostupná. Použijte BIN." => (
            "ZIP decompression unavailable. Use BIN.",
            "ZIP-Dekomprimierung nicht verfügbar. BIN verwenden.",
        ),
        "ZIP příliš velký" => ("ZIP too large", "ZIP zu groß"),
        "Zadejte API token z Instax Desktop" => (
            "Enter API token from Instax Desktop",
            "API-Token aus Instax Desktop eingeben",
        ),
        "Zadejte platnou IP adresu s portem a čtyřmístný PIN tiskárny." => (
            "Enter a valid IP address with port and a four-digit printer PIN.",
            "Gültige IP-Adresse mit Port und vierstellige Drucker-PIN eingeben.",
        ),
        "Zapněte tiskárnu před připojením datového USB kabelu. Přímý USB tisk je dostupný pro SHARE SP-3. Vybrané modely Link mají samostatnou USB diagnostiku. Použijte standardní sériový ovladač, nikoli WinUSB." => {
            (
                "Turn on the printer before connecting the USB data cable. Direct USB printing is available for SHARE SP-3. Selected Link models have separate USB diagnostics. Use the standard serial driver, not WinUSB.",
                "Schalten Sie den Drucker vor dem Anschluss des USB-Datenkabels ein. Direkter USB-Druck ist für SHARE SP-3 verfügbar. Ausgewählte Link-Modelle haben eine separate USB-Diagnose. Verwenden Sie den seriellen Standardtreiber, nicht WinUSB.",
            )
        }
        "Zapněte tiskárnu. Pro USB SP-3 připojte datový kabel až po zapnutí." => (
            "Turn on the printer. For SP-3 USB, connect the data cable after power-on.",
            "Drucker einschalten. Bei SP-3 USB das Datenkabel erst danach anschließen.",
        ),
        "Zastavit webserver" => ("Stop web server", "Webserver stoppen"),
        "Zatím žádný tisk." => ("No prints yet.", "Noch keine Drucke."),
        "Zavřený" => ("Closed", "Geschlossen"),
        "Zavřít" => ("Close", "Schließen"),
        "Zavřít do tray" => ("Close to tray", "In den Infobereich schließen"),
        "Zařízení" => ("Device", "Gerät"),
        "Zdroj" => ("Source", "Quelle"),
        "Zelená" => ("Green", "Grün"),
        "Zkontrolovat trasu" => ("Check route", "Route prüfen"),
        "Zkontrolujte tiskárnu a výtisk. Tisk se nebude opakovat automaticky." => (
            "Check printer and print. Printing will not retry automatically.",
            "Drucker und Ausdruck prüfen. Druck wird nicht automatisch wiederholt.",
        ),
        "Zkontrolujte výsledný ořez a stav tiskárny. Jeden tisk spotřebuje jeden film." => (
            "Check the final crop and printer status. One print uses one film sheet.",
            "Endgültigen Ausschnitt und Druckerstatus prüfen. Ein Druck verbraucht ein Filmblatt.",
        ),
        "Zkontrolujte výtisk ručně." => ("Check print manually.", "Ausdruck manuell prüfen."),
        "Zkontrolujte výtisk; tisk se nebude opakovat. Odpojte a znovu připojte tiskárnu až po kontrole." => {
            (
                "Check the print; it will not be repeated. Disconnect and reconnect only after checking.",
                "Prüfen Sie den Ausdruck; der Druck wird nicht wiederholt. Erst danach trennen und erneut verbinden.",
            )
        }
        "Zkušební rozpočty, nikoli ověřené limity Mini Link+. Měří se výstup našeho JPEG enkodéru, bez rotace pro konkrétní transport." => {
            (
                "Test budgets, not verified Mini Link+ limits. Measures our JPEG encoder output without transport-specific rotation.",
                "Testbudgets, keine bestätigten Mini Link+-Grenzen. Misst Ausgabe unseres JPEG-Encoders ohne transportspezifische Drehung.",
            )
        }
        "Zlatá hodina" => ("Golden hour", "Goldene Stunde"),
        "Změna režimu se použije až po novém připojení; během tisku se transport nepřepíná." => {
            (
                "Mode changes apply after reconnecting; transport is not switched during printing.",
                "Moduswechsel gelten nach Neuverbindung; kein Transportwechsel während des Drucks.",
            )
        }
        "Změna režimu, adresy nebo PINu se projeví až po novém ověření." => (
            "Mode, address or PIN changes apply after verification.",
            "Modus-, Adress- oder PIN-Änderungen gelten nach erneuter Prüfung.",
        ),
        "Změřit JPEG offline" => ("Measure JPEG offline", "JPEG offline messen"),
        "Znovu" => ("Redo", "Wiederholen"),
        "Zobrazit" => ("Show", "Anzeigen"),
        "Zobrazovat mřížku" => ("Show grid", "Raster anzeigen"),
        "Zpracování LUT" => ("Processing LUT", "LUT-Verarbeitung"),
        "Zpracovávám profil v paměti…" => (
            "Processing profile in memory…",
            "Profil wird im Speicher verarbeitet…",
        ),
        "Zpět" => ("Undo", "Rückgängig"),
        "Způsob připojení" => ("Connection method", "Verbindungsart"),
        "Zrcadlit" => ("Mirror", "Spiegeln"),
        "Zrušit" => ("Cancel", "Abbrechen"),
        "Zrušit načítání" => ("Cancel loading", "Laden abbrechen"),
        "Zrušit přenos před tiskem" => (
            "Cancel transfer before printing",
            "Übertragung vor Druck abbrechen",
        ),
        "Zrušit stahování" => ("Cancel download", "Download abbrechen"),
        "Zrušit výběr Bluetooth" => ("Clear Bluetooth selection", "Bluetooth-Auswahl aufheben"),
        "Ztmavení mimo výřez" => ("Darken outside crop", "Außerhalb des Ausschnitts abdunkeln"),
        "Závěr: {tail:?}" => ("Tail: {tail:?}", "Rest: {tail:?}"),
        "Záznam nebo náhled nenalezen" => (
            "Record or preview not found",
            "Eintrag oder Vorschau nicht gefunden",
        ),
        "dle JPEG /" => ("depends on JPEG /", "abhängig von JPEG /"),
        "dle JPEG / " => ("depends on JPEG / ", "abhängig von JPEG / "),
        "došel film" => ("out of film", "Film leer"),
        "kód" => ("code", "Code"),
        "nativní" => ("native", "nativ"),
        "nebo vyberte soubor pomocí tlačítka" => (
            "or select a file using the button",
            "oder Datei über die Schaltfläche wählen",
        ),
        "nedostupné:" => ("unavailable:", "nicht verfügbar:"),
        "název INSTAX · ověřit" => ("INSTAX name · verify", "INSTAX-Name · prüfen"),
        "obsazeno" => ("busy", "belegt"),
        "odmítnut:" => ("rejected:", "abgelehnt:"),
        "otevřený kryt" => ("cover open", "Deckel offen"),
        "ověřené balíky" => ("verified packages", "geprüfte Pakete"),
        "potvrzeno počítadlem a filmem" => {
            ("counter and film confirmed", "Zähler und Film bestätigt")
        }
        "potvrzených bloků" => ("blocks acknowledged", "Blöcke bestätigt"),
        "pouze diagnostika" => ("diagnostics only", "nur Diagnose"),
        "pouze první snímek" => ("first frame only", "nur erstes Bild"),
        "rezervace tiskárny" => ("reserving printer", "Drucker reservieren"),
        "rozdíly" => ("differences", "Unterschiede"),
        "ruším testovací obraz" => ("cancelling test image", "Testbild wird verworfen"),
        "selhala" => ("failed", "fehlgeschlagen"),
        "slabá baterie" => ("low battery", "Akku schwach"),
        "test potvrzen" => ("test confirmed", "Test bestätigt"),
        "tisk a vysouvání filmu" => ("printing and ejecting film", "Druck und Filmauswurf"),
        "tisk zahájen, čekám na film" => (
            "print started, waiting for film",
            "Druck gestartet, warte auf Film",
        ),
        "velikost či data odmítnuty" => ("size or data rejected", "Größe oder Daten abgelehnt"),
        "výsledek neznámý" => ("outcome unknown", "Ergebnis unbekannt"),
        "{a} × {b} × {c} · {} uložených trojic" => (
            "{a} × {b} × {c} · {} stored triples",
            "{a} × {b} × {c} · {} gespeicherte Tripel",
        ),
        "{} B / {} B · kvalita {} / 100 · průměrná absolutní odchylka RGB {:.2} / 255" => (
            "{} B / {} B · quality {} / 100 · mean absolute RGB error {:.2} / 255",
            "{} B / {} B · Qualität {} / 100 · mittlere absolute RGB-Abweichung {:.2} / 255",
        ),
        "{} PRF, {} YAML, {} rozdíly" => (
            "{} PRF, {} YAML, {} differences",
            "{} PRF, {} YAML, {} Unterschiede",
        ),
        "{} · {} souborů" => ("{} · {} files", "{} · {} Dateien"),
        "{} × {} px · offline fotografie max. 1600 px, výřez v rozlišení zvoleném při převzetí" => {
            (
                "{} × {} px · offline photo max. 1600 px, crop at selected import resolution",
                "{} × {} px · Offline-Foto max. 1600 px, Ausschnitt in gewählter Übernahmeauflösung",
            )
        }
        "· Pozor: zdrojová IP není v 192.168.0.x. Pokud nepoužíváte proxy/router, připojte Wi-Fi INSTAX." => {
            (
                "· Warning: source IP is outside 192.168.0.x. Unless using a proxy/router, connect to INSTAX Wi-Fi.",
                "· Warnung: Quell-IP liegt außerhalb 192.168.0.x. Ohne Proxy/Router INSTAX-WLAN verbinden.",
            )
        }
        "· alespoň jeden kanál na 0/255:" => (
            "· at least one channel at 0/255:",
            "· mindestens ein Kanal bei 0/255:",
        ),
        "· nabíjení" => ("· charging", "· lädt"),
        "· neopakujte tisk s novým ID." => (
            "· do not retry print with a new ID.",
            "· Druck nicht mit neuer ID wiederholen.",
        ),
        "· ověřuji stav stejné úlohy" => (
            "· checking status of the same job",
            "· Status desselben Auftrags wird geprüft",
        ),
        "· téměř bílá:" => ("· near white:", "· fast weiß:"),
        "Údaje poskytuje nativní Rust worker." => (
            "Data provided by native Rust worker.",
            "Daten vom nativen Rust-Worker.",
        ),
        "Úložiště není dostupné, tisk zakázán" => (
            "Storage unavailable, printing disabled",
            "Speicher nicht verfügbar, Drucken gesperrt",
        ),
        "Úložiště není dostupné; exportujte JSON." => (
            "Storage unavailable; export JSON.",
            "Speicher nicht verfügbar; JSON exportieren.",
        ),
        "Úpravy fotografie" => ("Photo adjustments", "Fotobearbeitung"),
        "Úroveň baterie" => ("Battery level", "Akkustand"),
        "ČB" => ("B&W", "S/W"),
        "Časovače (raw)" => ("Timers (raw)", "Timer (raw)"),
        "Časovače 0102" => ("0102 timers", "0102-Timer"),
        "Časovače B8/00" => ("B8/00 timers", "B8/00-Timer"),
        "Časovače nejsou dostupné: {e}" => {
            ("Timers unavailable: {e}", "Timer nicht verfügbar: {e}")
        }
        "Čeká na přihlášení." => ("Waiting for sign-in.", "Warte auf Anmeldung."),
        "Čeká na připojení." => ("Waiting for connection.", "Warte auf Verbindung."),
        "Čeká na tiskový worker" => ("Waiting for print worker", "Warte auf Druck-Worker"),
        "Čeká se na dokončení předchozího čtení." => (
            "Waiting for the previous read to finish.",
            "Vorheriger Lesevorgang wird abgeschlossen.",
        ),
        "Čekám bez dotazování na mechanismus" => (
            "Waiting without polling the mechanism",
            "Warten ohne Abfrage der Mechanik",
        ),
        "Černobílá" => ("Monochrome", "Schwarzweiß"),
        "Červená" => ("Red", "Rot"),
        "Čtení Link časovačů selhalo; ověřuji spojení znovu." => (
            "Reading Link timers failed; rechecking connection.",
            "Lesen der Link-Timer fehlgeschlagen; Verbindung wird erneut geprüft.",
        ),
        "čekám na potvrzení výtisku" => (
            "waiting for print confirmation",
            "warte auf Druckbestätigung",
        ),
        "čekání na vysunutí" => ("waiting for ejection", "warte auf Auswurf"),
        "Řez první osou" => ("Slice along first axis", "Schnitt entlang erster Achse"),
        "Živá" => ("Vivid", "Lebendig"),
        "Živé barvy" => ("Vivid", "Lebendig"),
        "Živý náhled barev je orientační; finální PNG zpracuje Rust v plném rozlišení." => {
            (
                "Live color preview is approximate; Rust processes the final PNG at full resolution.",
                "Live-Farbvorschau ist näherungsweise; Rust verarbeitet das endgültige PNG in voller Auflösung.",
            )
        }
        "Živý náhled je orientační. Finální PNG vytváří Rust, včetně doostření." => (
            "Live preview is approximate. Rust creates the final PNG, including sharpening.",
            "Live-Vorschau ist näherungsweise. Rust erstellt das endgültige PNG einschließlich Schärfung.",
        ),
        "Žádná autorizovaná Bluetooth tiskárna. Použijte ruční výběr." => (
            "No authorized Bluetooth printer. Use manual selection.",
            "Kein autorisierter Bluetooth-Drucker. Manuell auswählen.",
        ),
        "Žádná autorizovaná USB tiskárna pro tisk. Použijte ruční výběr." => (
            "No authorized USB printer for printing. Use manual selection.",
            "Kein autorisierter USB-Drucker zum Drucken. Verwenden Sie die manuelle Auswahl.",
        ),
        "Žádná tisková úloha" => ("No print job", "Kein Druckauftrag"),
        "Žádné" => ("None", "Keine"),
        "Žádné úlohy" => ("No jobs", "Keine Aufträge"),
        "Žádný soubor · JPG, PNG, HEIC, AVIF…" => (
            "No file · JPG, PNG, HEIC, AVIF…",
            "Keine Datei · JPG, PNG, HEIC, AVIF…",
        ),
        "← Zpět" => ("← Back", "← Zurück"),
        "↶ Zpět" => ("↶ Undo", "↶ Rückgängig"),
        "↷ Vpřed" => ("↷ Redo", "↷ Wiederholen"),
        "○ Nepotvrzeno" => ("○ Unconfirmed", "○ Unbestätigt"),
        "○ Nepřipojeno" => ("○ Disconnected", "○ Nicht verbunden"),
        "○ Ochrana neověřena" => ("○ Keep-awake unverified", "○ Wachhalten unbestätigt"),
        "○ Ochrana vypnuta" => ("○ Keep-awake off", "○ Wachhalten aus"),
        "○ Tiskárna nedostupná" => ("○ Printer unavailable", "○ Drucker nicht verfügbar"),
        "● B8/01 potvrzen" => ("● B8/01 acknowledged", "● B8/01 bestätigt"),
        "● Připojeno" => ("● Connected", "● Verbunden"),
        "● Server běží" => ("● Server running", "● Server läuft"),
        "⛶ Pracovní režim" => ("⛶ Workspace mode", "⛶ Arbeitsmodus"),
        "⛶ Ukončit pracovní režim" => ("⛶ Exit workspace mode", "⛶ Arbeitsmodus verlassen"),
        "⟳ Automaticky detekovat" => ("⟳ Auto-detect", "⟳ Automatisch erkennen"),
        _ => return None,
    })
}
