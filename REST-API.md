# Instax Desktop 1.0.7 · REST API v1

Webserver se spouští v desktopovém nastavení **Web API**, nebo automaticky tlačítkem **Web Studio**. Výchozí URL je http://127.0.0.1:8787/. Tiskárnu nejprve připojte v desktopovém průvodci (USB doporučeno, Wi-Fi volitelná). USB umožní ponechat počítač v domácí LAN. Webové GUI i REST API sdílí jeden existující tiskový worker. Fungují i při minimalizaci do tray.

## Přístup a bezpečnost

- Všechny `/api/v1/*` endpointy vyžadují `Authorization: Bearer <token>`. Výjimka: `/api/v1/session` přijímá jednorázový lokální launch ticket. Lokální relace platí 8 hodin a je omezená na loopback; API token zůstává platný do zastavení serveru.
- Token je náhodný, 256bitový, platný pouze do zastavení serveru. Zkopírujte ho v okně Web API. Není součástí webové stránky ani URL.
- Výchozí vazba je `127.0.0.1`. Volitelně lze vybrat LAN (`0.0.0.0`); používejte jen důvěryhodnou síť. HTTP **není šifrované**. Nenastavujte přesměrování portu z internetu. Windows Firewall se nemění automaticky.
- CORS není povoleno. Browserový JavaScript spouštějte ze stejného originu jako webserver (např. konzole na jeho stránce); z jiné domény použijte vlastní serverový proxy s TLS a autentizací. Node.js tento limit prohlížeče nemá.
- Nahrává se původní soubor jako binární tělo, nikoliv base64/JSON/multipart. `Content-Length` musí být známý (prohlížeč/Node ho u File/Blob/Buffer nastaví sám).
- Max. 128 MiB na upload a 64 MP pro výsledný dekódovaný originál. U AVIF se pixelový limit ověřuje až po dekódování; služba není určena pro nedůvěryhodné klienty. Velké originály vyžadují RAM. Server zpracovává požadavky sériově; po dobu dekódování se status může opozdit.
- Originál se neukládá na disk. Uchovává se maximálně 12 posledních úloh a jejich náhledů podle modelu v RAM; po naplnění se nejstarší neaktivní úloha odstraní. Restart ruší historii aktuálních webových úloh v RAM i token. Trvalý lokální žurnál a historie prohlížeče mají vlastní pravidla uvedená níže.

## Endpointy

| Metoda | Cesta | Popis |
|---|---|---|
| GET | `/` | Web GUI |
| GET | `/docs` | Tato dokumentace (Markdown) |
| GET | `/docs-ui` | Studio s dokumentací v dialogu |
| GET | `/advanced` | Rozšířené Studio / FDIA |
| GET | `/api/v1/printers` | Dostupná zařízení, aktivní ID, generace, oprávnění výběru |
| POST | `/api/v1/printers/{printer_id}/select` | Vybrat konkrétní zařízení (loopback) |
| POST | `/api/v1/printers/scan?transport=usb` | Vyhledat USB zařízení (loopback) |
| POST | `/api/v1/printers/scan?transport=ble` | Vyhledat Bluetooth zařízení (loopback) |
| GET | `/api/v1/status` | Stav tiskárny a serveru, generace spojení, instance |
| POST | `/api/v1/session` | Jednorázový lokální ticket → bearer relace |
| POST | `/api/v1/logout` | Zneplatnění lokální relace |
| POST | `/api/v1/source-preview` | Dekódování originálu na PNG max. 1600 px, bez založení úlohy |
| POST | `/api/v1/jobs` | Nahraje originál, vytvoří draft, zatím netiskne |
| GET | `/api/v1/jobs/{id}` | Stav úlohy |
| GET | `/api/v1/jobs/{id}/preview` | PNG podle modelu |
| POST | `/api/v1/jobs/{id}/print` | Požádá o tisk jedné fotografie |
| GET | `/api/v1/jobs` | Úlohy aktuálního webserveru |
| GET | `/api/v1/history` | Lokální žurnál až 60 pokusů, jen loopback |
| GET | `/api/v1/history/{id}/thumbnail` | Malý JPEG náhled z žurnálu, jen loopback |
| POST | `/api/v1/studio/action` | Připojení, odpojení, obnovení, keep-alive (loopback) |
| POST | `/api/v1/proof/{format}` | PNG bez tisku (sp1, mini, square, wide) |
| POST | `/api/v1/research/fdia` | Analýza ověřeného archivu profilů |
| POST | `/api/v1/research/fdia-preview` | Experimentální PNG výzkumný render |
| GET | `/api/v1/firmware` | Instalovaná verze a katalog oficiálních zdrojů |
| POST | `/api/v1/firmware/inspect` | Offline kontrola balíčku SHARE (loopback) |

### Nahrání originálu

`POST /api/v1/jobs?rotate=0&zoom=1&x=0.5&y=0.5`

Content-Type: `application/octet-stream` (nebo běžné image/*). Typ se určuje z obsahu. JPEG, PNG, WebP, HEIC/HEIF, AVIF, TIFF, BMP, GIF, ICO dle společného dekodéru. Bez přípon v HTTP těle se AVIF a HEIF rozpoznávají podle ISO BMFF značek. EXIF orientace dle možností dekodéru, následně uživatelská rotace, ořez a korekce. Výchozí je největší čtverec uprostřed originálu, bez deformace. Průhlednost na bílém podkladu.

| Parametr | Rozsah | Výchozí |
|---|---|---|
| rotate | 0,90,180,270 (po směru hodin) | 0 |
| zoom | 1–8 | 1 |
| x, y | 0–1 (pozice v dostupném rozsahu ořezu po rotaci) | 0.5 |
| brightness, contrast, saturation, warmth, tint | -100 až 100 | 0 |
| sharpness | 0–100 | 0 |
| shadows, highlights, midtones | -100 až 100 | 0 |

Úspěch HTTP 201:

```json
{"id":1,"phase":"draft","progress":0.0,"message":"Náhled připraven"}
```

`GET /api/v1/jobs/1/preview` vrací binární `image/png`, shodný logický obraz s tiskem před interní rotací protokolu SP-3. Není simulací fyzikálních barev filmu.

### Tisk a stav

`POST /api/v1/jobs/1/print` bez těla, HTTP 202. Odeslání není potvrzení fyzického tisku. Kontrolujte `GET /api/v1/jobs/1`:

- `draft`: připraven, žádný tisk nebyl požadován.
- `queued`: přijat požadavek, čeká na GUI/worker.
- `printing`: zpracování tiskové transakce, `progress` je 0 až 1.
- `printed`: protokol potvrdil dokončení.
- `failed`: transakce selhala před nevratnou fází.
- `uncertain`: tisk mohl proběhnout. Ověřte fyzický výtisk a odblokujte tisk v desktopovém GUI. Nevytvářejte nový job automaticky.

Opakování `POST .../print` se stejným ID vrátí existující stav a nespustí nový tisk. Platí v rámci jedné běžící instance serveru a nevyřazené historie. Pokud job už neexistuje, dostanete 404. V jednu chvíli je povolen právě jeden aktivní webový job; pokud desktopový tisk vyhraje souběh, webový job bude bezpečně odmítnut před tiskem. Nový výtisk stejného obrázku vyžaduje nové ID. Při ztrátě HTTP odpovědi se dotazujte na stav stejného ID.

`GET /api/v1/status` vrací verzi, `max_upload_bytes`, `web_busy` a `printer` (online, ready, busy, uncertain, model, connection, film, battery, keep_awake, wake_ack). `connection` je např. `USB · COM5` nebo `Wi-Fi · 192.168.0.251:8080` (null při offline). Hodnoty vycházejí z poslední telemetrie; připojení je nutné udržovat v desktopu. Před tiskem worker znovu ověřuje vlastní stav spojení. API neumožňuje měnit PIN, IP ani napájení tiskárny.

### JavaScript v prohlížeči (stejný origin)

```js
// File pochází např. z <input type="file" id="photo">.
const file = document.querySelector('#photo').files[0];
const token = 'VLOZTE_TOKEN';
const headers = { Authorization: `Bearer ${token}` };
async function request(path, options = {}) {
  const response = await fetch('/api/v1/' + path, {
    ...options, headers: {...headers, ...options.headers}
  });
  if (!response.ok) throw new Error(await response.text());
  return response;
}
const job = await (await request('jobs', {
  method: 'POST',
  headers: {'Content-Type': 'application/octet-stream'},
  body: file // celý původní soubor, server ho ořízne a přepočítá
})).json();
const png = await (await request(`jobs/${job.id}/preview`)).blob();
const url = URL.createObjectURL(png);
const preview = new Image(); preview.src = url;
preview.addEventListener('load', () => URL.revokeObjectURL(url), {once:true});
document.body.append(preview);
// Po kontrole náhledu samostatně:
if (confirm('Vytisknout jednu fotografii?')) {
  const accepted = await (await request(`jobs/${job.id}/print`, {method:'POST'})).json();
  console.log(accepted);
}
console.log(await (await request(`jobs/${job.id}`)).json());
```

### Node.js 20+ (externí aplikace, automatizace)

```js
import { readFile } from 'node:fs/promises';
const base = 'http://127.0.0.1:8787/api/v1/';
const headers = {Authorization: `Bearer ${process.env.INSTAX_TOKEN}`};
async function req(path, init={}) {
  const r = await fetch(base+path, {...init, headers:{...headers,...init.headers}});
  if (!r.ok) throw new Error(await r.text());
  return r.json();
}
const img = await readFile('original.heic');
const job = await req('jobs?rotate=0', {
  method:'POST', headers:{'Content-Type':'application/octet-stream'}, body:img
});
console.log('Draft:', job);
// Povolit výhradně při explicitním požadavku na jeden výtisk:
if (process.argv.includes('--print')) {
  console.log(await req(`jobs/${job.id}/print`, {method:'POST'}));
  for (;;) {
    const state = await req(`jobs/${job.id}`);
    console.log(state);
    if (['printed','failed','uncertain'].includes(state.phase)) break;
    await new Promise(resolve=>setTimeout(resolve,1500));
  }
}
```

Příklad curl (PowerShell):

```powershell
$headers = "Authorization: Bearer $env:INSTAX_TOKEN"
curl.exe -H $headers -H "Content-Type: application/octet-stream" --data-binary "@C:\Photos\original.jpg" "http://127.0.0.1:8787/api/v1/jobs"
# Po kontrole ID (například 1) a náhledu:
curl.exe -H $headers -X POST "http://127.0.0.1:8787/api/v1/jobs/1/print"
curl.exe -H $headers "http://127.0.0.1:8787/api/v1/jobs/1"
```

## Chybové kódy

400 neplatné parametry / neúplný upload; 401 chybějící či chybný token; 404 neexistující endpoint/úloha; 409 tiskárna není připravena či obsazena; 411 chybějící Content-Length; 413 soubor příliš velký; 422 chyba dekódování; 500 interní chyba exportu; 503 server se vypíná. Chyby API mají JSON `{"error":"..."}`. HTTP přenos probíhá sériově; neodesílejte nekonečné nebo pomalé uploady.

## Stav baterie (0.1.7)

V objektu `printer` z GET status je `battery` původní surová 3bitová hodnota (0–7), `battery_level` nabití 0–3, `charging` boolean pro USB napájení. `cover_open_hint` je neověřený stavový bit, nikoli potvrzená detekce krytu. Bez získaných informací mají hodnoty `null`.


## Modely od 0.2.0

`GET /api/v1/status` vrací `printer.model`, `firmware`, `total`, `width` a `height`. SP-2 je experimentální přes Wi-Fi (600×800), SP-3 800×800. SP-1 není tisknutelný. Při změně modelu musí klient zahodit starý draft a vytvořit nový; server odmítne tisk draftu pro jiný model s HTTP 409. Doporučeno vždy nejprve připojit tiskárnu, až potom nahrávat obraz. Draft vytvořený bez detekovaného modelu je pouze náhled SP-3 a po připojení je nutné jej vytvořit znovu. CORS není povoleno; použijte stejný origin nebo autorizovaný lokální bridge, nikoli vystavení tokenu cizí stránce.

### Lokální otevření webu od verze 0.2.1
Desktopové tlačítko vytváří jednorázový náhodný ticket (60 s) v URL fragmentu. GUI jej jednou vymění za bearer přes `POST /api/v1/session` pouze z loopbacku. Ticket není běžný REST API token. LAN klienti nadále používají standardní Authorization: Bearer. Po reloadu lze stránku znovu otevřít z desktopu. Všechny tiskové úlohy využívají vybraný transport USB/TCP/BLE; formát určuje připojená tiskárna.

### GET /api/v1/jobs

Requires the same authorization as other API routes. Returns `{ "jobs": [...] }`, newest first, excluding drafts. Only retained web jobs (up to 12 total including drafts) from this server process; no persistent archive or desktop print history. GET does not trigger a print.

## Persistent local print history (0.2.7)

`GET /api/v1/history` returns `{entries, warning, thumbnails}`. Each entry contains `id`, `started` and `finished` (Unix UTC seconds), `source` (`desktop` or `web`), `model`, `connection`, `width`, `height`, `outcome` (`printing`, `printed`, `failed`, `uncertain`), `message` and a boolean `thumbnail`. Records are created immediately before dispatch to the print worker; drafts and rejected requests are not print attempts. The journal retains the latest 60 attempts.

`GET /api/v1/history/{id}/thumbnail` returns `image/jpeg` if available. Both endpoints require the existing authorization header and a loopback peer; LAN clients receive HTTP 403, even with a valid API token. History thumbnails are private and are not public static assets. Existing `GET /api/v1/jobs` is unchanged and remains the current server's job list. No history endpoint can replay a print.

Manage deletion and thumbnail retention from the desktop History dialog. The journal is stored in `%LOCALAPPDATA%/Instax Desktop/print-history.json`; thumbnails contain at most 160 px on the longest edge, not the original photo. The JSON file is not encrypted. A failed journal write is reported in the History window; printing is not blocked solely because the history storage is unavailable. An interrupted, recorded print is marked uncertain on restart and requires manual acknowledgement in the desktop app before a new print can be started.

### Digital tone statistics (0.3.3)
Job JSON includes `print_stats` with counts `pixels`, `near_black`, `near_white`, `channel_endpoints`. These describe the prepared RGB raster, not film appearance. Near-black means all three channels <= 5, near-white all >= 250; endpoints means any channel is 0 or 255. Zero adjustment values retain the old render path. BLE compression may change actual transported pixels.

## Web Studio 0.4.0: mirror and FDIA research

`POST /api/v1/jobs` accepts the new optional `mirror=0|1` (default 0). Reflection is horizontal in the rotated coordinate system, after rotation and before crop. Existing clients need not change. The embedded web UI uses the same server-side rendering path.

`POST /api/v1/research/fdia` (authenticated, raw binary body, known Content-Length, maximum 24 MiB) accepts the user's `INSTAX-ENGINE-PROFILES.zip`. The route reads the archive in memory, verifies the three previously audited SHA-256 hashes, and returns JSON: `packs`, `differences`, `presets`, `profiles` (including bounded stored curve/slice samples), `parameters` (decoded numeric DAT), `setup12_10` and `setup12_10_formula`. Values are stored-code research, not calibrated RGB or print settings. It never schedules a job or alters the printer. Rejected archive: 422; busy printer/job: 409; empty/oversize: 400/413; missing length: 411. HTTP service remains serial and the request can temporarily delay status reads. Existing authentication, local history restrictions and LAN warnings apply.

### 0.4.1: locale metadata

`GET /api/v1/status` additionally returns `language` (`cs`, `en`, `de`), the effective desktop UI language. This is additive metadata, not a change to any job state or command. The UI also loads the public same-origin `/locale.js` containing only this resolved language; no auth token or printer data is exposed there. The web client may override its presentation language locally.

### Výzkumný render FDIA (0.4.2)

`POST /api/v1/research/fdia-preview?first=0&second=none&strength=100` s existujícím Bearer tokenem. Binární tělo: 4 B délka ZIP (BE), celý ověřený `INSTAX-ENGINE-PROFILES.zip`, PNG (max 1600 px na osu). Odpověď PNG. Podrobnosti, omezení a indexy viz `FDIA-RENDER-0.4.2.md` a `src/fdia_render.rs`. Nevytváří tiskovou úlohu.

### Rozšíření FDIA preview (0.4.3)

Stávající `POST /api/v1/research/fdia-preview` podporuje navíc volitelné query parametry `profiles=0|1` (výchozí 1) a `exposure`, `wb`, `noise`, `detail`, `softness` (0–100, výchozí 0). Jde o nezávislé výzkumné korekce, nikoli originální FDIA algoritmy. Při `profiles=0` se 3D profily nepoužijí; archiv je stále vyžadován. Formát požadavku i PNG odpověď zůstávají beze změny. Tato cesta nikdy nevytváří tiskovou úlohu.

## 0.4.4 – finální korekce a export bez tiskové úlohy

`POST /api/v1/jobs` nově přijímá pět volitelných celočíselných parametrů 0–100:
`finish-exposure`, `finish-wb`, `finish-noise`, `finish-detail`, `finish-softness`.
Výchozí hodnota všech je 0 (dřívější obrazová cesta beze změny). Duplicitní nebo neplatné parametry vracejí 400. Automatika se vyhodnocuje po ořezu a ručních korekcích na přesném logickém rastru. Hodnota `finish_analysis` v odpovědi je null při vypnutí všech korekcí, jinak obsahuje odhad expozice, neutrální vzorky a navrhované RGB zisky před použitím zvolené intenzity.

`POST /api/v1/proof/mini`, `/api/v1/proof/square`, `/api/v1/proof/wide` přijímají stejné obrazové parametry a stejné binární tělo jako `/jobs`. Vyžadují běžný bearer token, ale nevytvářejí job, nevyžadují tiskárnu a vracejí `image/png` (600 × 800, 800 × 800, 1260 × 840). Jiný poměr stran přepočítá výřez. Náhled není simulace fyzického filmu. Příklad PowerShell:

```powershell
curl.exe -H "Authorization: Bearer $env:INSTAX_TOKEN" -H "Content-Type: application/octet-stream" --data-binary "@C:\Photos\original.jpg" "http://127.0.0.1:8787/api/v1/proof/square?finish-exposure=35&finish-wb=35&finish-noise=10&finish-detail=15" --output proof.png
```

Tyto korekce jsou vlastní nezávislé algoritmy, nikoli rekonstrukce proprietárního FDIA. Originální LUT a 3D profily zůstávají výhradně v offline výzkumném režimu. JPEG a fyzický transport používají původní worker. Nezaměňujte logický PNG za bitově shodný dekódovaný BLE JPEG.

## 0.4.6 Original Studio
`GET /` serves the original Studio with native adapter; `GET /advanced` serves the extended prior Studio. Authenticated `POST /api/v1/studio/action?connect=auto|usb|wifi|ble`, `?disconnect=1`, `?refresh=1`, `?keep=0|1` (one query parameter, loopback only) queues a bounded native action. HTTP 202 is acceptance, not connection confirmation; poll `/api/v1/status`. No changes to arbitrary hardware commands or print confirmation. Status also returns `local`, `accent`, `printer.printable` and `printer.auto_search`. `POST /api/v1/proof/sp1` renders 480×640 PNG; optional `fit=cover|fit` and `gamma=0.4..2.5` for image proof and job preparation, defaults cover and 1. No automatic print.

## 0.4.7 Studio geometry
`POST /api/v1/jobs?geometry=studio&rotate=-35.4&fit=cover&mirror=0&zoom=1&x=0.5&y=0.5` and the proof endpoints accept the same opt-in `geometry=studio` option. Angles are finite decimal degrees in [-180,180]. Geometry matches the standalone editor's screen-space mirror and rotated crop axes, using bilinear resampling; the default legacy API geometry remains quarter-turn only. Status adds nullable `printer.connection_issue` (`usb_busy`, `usb_open`, `wifi_config`, `connection_failed`) for localized user guidance. It does not expose raw connection error details. History gallery photos are browser-local, not a new server storage API.


## 0.4.9 – Firmware a historie ve Studiu

`GET /api/v1/firmware` (Bearer) vrací `model`, `installed`, `sources` (položky `model`, `url`, `method`) a `flash_supported: false`. Hodnoty instalované verze jsou poslední známá telemetrie, nikoli ověření nejnovější dostupné verze. Katalog odkazuje na původní oficiální zdroje, není živě aktualizovaný.

`POST /api/v1/firmware/inspect?format=hex` (případně `format=zip` nebo `format=apk`) přijímá binární obsah souboru SHARE do 16 MiB (APK do 64 MiB), vyžaduje známý Content-Length, autorizaci a loopback. Při aktivním tisku nebo obsazené tiskárně vrátí 409. Kontroluje strukturu Intel HEX, kontrolní součty a SHA-256, u ZIP/APK hledá známé SHARE položky. Odpověď je JSON `{reports: ["…"], flash_supported: false}`. Neověřený/poškozený formát vrátí 422. Nejde o kontrolu kryptografického podpisu ani kompatibility s konkrétním zařízením. Nikdy nezapisuje do tiskárny a nevytváří tiskovou úlohu; soubor zpracovává v RAM. Velké nebo jiné APK lze jako dosud analyzovat v nativním firmware dialogu.

Webový krok Historie zachovává plné snímky z IndexedDB a nově zobrazuje oddělenou galerii potvrzených záznamů z desktopového žurnálu (`outcome=printed`). Lokální žurnál obsahuje pouze existující malé JPEG náhledy; nelze z něj získat původní fotografii ani automaticky opakovat tisk. LAN klientům se lokální žurnál nezpřístupňuje. Originály a obnova editace v prohlížeči zůstávají jeho vlastní lokální funkcí.

Dokumentace se v hlavním Studiu otevírá prostřednictvím nativního HTML dialogu, `/docs` zůstává kompatibilní pro skripty a stažení.

## Bundled firmware (1.0.0)

Authenticated `GET /api/v1/firmware` includes `bundled`, a schema-versioned manifest of extracted vendor assets, with model, variant, filename-derived version, byte count, source path and SHA-256. `GET /api/v1/firmware/bundle` returns the complete original-file ZIP after checking every hash. Use the same Bearer token as other endpoints. This is an asset catalog, not an update service. `flash_supported` is false, and no route writes firmware to a printer. SHA-256 does not authenticate the publisher, prove a valid vendor signature or establish hardware compatibility.

## Embedded SHARE reference check (1.0.1)

Authenticated `GET /api/v1/firmware/share?model=SP-2` or `?model=SP-3` checks the bundled archive and exact decoded reference hash in RAM. Returns `model`, `reports`, `reference_match: true`, `flash_supported: false` on success; 400 for other model names, 409 during printer activity, 422 on inspection failure. No upload or device connection is needed, and no printer commands are sent. The report does not verify installed version, vendor signature or compatibility.

## SHARE protocol research (1.0.2)

`GET /api/v1/firmware/share?model=SP-3` (or `SP-2`) now includes a `simulation` object with the model, image and block sizes, acknowledged blocks, request frames/bytes, synthetic reserve and program-number checks, `image_matches`, `transport: "in_memory_only"` and `flash_supported: false`. All acknowledgements in this operation are synthetic. No network connection to the printer is made. Actual C6 result reading is available only in the native Windows firmware dialog. See `SHARE-UPDATE-1.0.2.md`.

### 1.0.3 SHARE update coordination (loopback only)

Authenticated `GET /api/v1/firmware/update` returns update status. `POST /api/v1/firmware/update?action=prepare` queues read-only preflight, `POST ...?action=verify` queues post-update verification; poll GET. HTTP 403 for LAN, 409 for conflicting operations. No REST write/flash action exists. `printer.firmware_pending` in status blocks printing independently of uncertain print jobs. `printer.share_update` is local-only. See SHARE-UPDATE-1.0.3.md for limitations.

### 1.0.7 firmware status and USB checks

`GET /api/v1/firmware/update` now also returns `installed`, `target`, `version_state`, `read_supported`, `write_supported`, `battery_level`, `uncertain`. Version comparison is against the local SHARE package only. `read_supported` allows an attempted read-only check; actual USB C6 replies are not confirmed. `write_supported` denotes the existing experimental Wi-Fi transport capability, not a certified flash path. `POST ...?action=prepare` supports connected idle SP-3 USB and SP-2/SP-3 Wi-Fi; post-update verification retains the journal's original connection guard. See FIRMWARE-UX-1.0.7.md.

## Výběr tiskárny (1.0.7)

`GET /api/v1/printers` vrátí `printers` (pole), `active_id` (ID nebo null),
`generation` a `can_select`. Každé zařízení má `id` (64 malých hex znaků),
`name`, `model` (nebo null), `transport` (usb/ble/wifi), `connection`,
`active`, `verified`, `film` a `battery_level`. Neaktivní USB stav je
poslední přečtená hodnota; BLE kandidát není ověřen do připojení. USB ID
vychází z unikátního identifikátoru, BLE z identifikátoru Windows; Wi-Fi ID
označuje aktuální síťový endpoint, nikoli jedinečný fyzický kus.

`POST /api/v1/printers/{printer_id}/select` přijímá ID pouze ze seznamu.
202 znamená přijetí požadavku, nikoli potvrzené připojení. Opakovaně čtěte
status/seznam a ověřte `active_id` a `printer.online`. 404 znamená
neznámé zařízení, 409 probíhající operaci, tisk nebo nutnou kontrolu.
Výběr a vyhledávání jsou stejně jako dosavadní studio/action pouze z loopbacku;
autentizovaný LAN klient může seznam číst a tisknout na aktivní tiskárnu.
Připojení Wi-Fi se nadále nastavuje v desktopu. Fyzický worker obsluhuje jednu
tiskárnu v daném okamžiku.

Volitelný parametr `printer_id` u `POST /api/v1/jobs?printer_id=...`
vyžaduje, aby uvedené zařízení bylo aktivní. Návrh vždy ukládá `printer_id`
a `generation`; změna zařízení vyžaduje nový náhled. Stará volání bez
parametru fungují s právě aktivní tiskárnou. Tiskový worker ověřuje identitu
ještě před přenosem. `POST /api/v1/jobs/{id}/print` nepřepíná zařízení.

### PowerShell
```powershell
$base = 'http://127.0.0.1:8787/api/v1'
$headers = @{ Authorization = 'Bearer ' + $token }
$list = Invoke-RestMethod "$base/printers" -Headers $headers
$list.printers | Format-Table id,name,transport,active,verified
# Vyberte konkrétní ID ze seznamu, ne automaticky první položku.
$id = '<printer_id>'
Invoke-RestMethod "$base/printers/$id/select" -Method Post -Headers $headers
# Po ověření active_id a printer.online:
Invoke-RestMethod "$base/jobs?printer_id=$id" -Method Post -Headers $headers -ContentType 'application/octet-stream' -InFile 'C:\photo.jpg'
```

### Battery presentation

`battery_level` remains the protocol-derived level 0–3, not a percentage. `charging` is a boolean (null if unknown); device list entries also expose it. The GUI renders three segments with localized status labels. A high level does not necessarily mean exactly 100%.

### External firmware (1.0.8)

Firmware is read from firmware/firmware.zip next to the executable. GET /api/v1/firmware includes bundled.available (presence and bounded size, not verified integrity); GET /api/v1/firmware/update includes package_available. Bundle download and SHARE inspection verify against the pinned reference manifest, returning an error for missing or invalid assets. Existing routes and flash restrictions remain.

## 1.0.13 everyday features

The printer status includes alias names, `cost_per_print`, `cost_currency` and `queue` counts. Authenticated POST `/api/v1/jobs/{id}/defer` moves a current valid draft into the bounded RAM-only prepared queue, without printing. Repeated deferral is idempotent for a retained job. Review and removal are desktop operations. Authenticated local-only GET `/api/v1/history/{id}/proof` retrieves an opted-in confirmed print raster when available. It does not expose an original source image.


### 1.0.21: Film cost estimates

`printer.cost_per_print` is the effective per-exposure cost in `cost_currency`. `cost_approximate` distinguishes defaults from a manually configured positive price; `cost_model` names the printer profile used. A zero manual setting selects a model-family estimate. `film-prices.json` next to the executable overrides embedded defaults on application restart. The estimate is not a live quote or FX conversion.
