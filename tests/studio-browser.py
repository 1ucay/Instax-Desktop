"""Optional Playwright browser integration test. Mock only the HTTP boundary; no printer."""
from pathlib import Path
from urllib.parse import urlparse
from playwright.sync_api import sync_playwright
import json, os, io
from PIL import Image
ROOT=Path(__file__).resolve().parents[1]/'assets/web'
blob=io.BytesIO(); Image.new('RGB',(800,800),(70,140,210)).save(blob,'PNG'); png=blob.getvalue()
state={'online':False,'ready':False,'printable':False,'auto_search':True,'busy':False,'uncertain':False}; calls=[]; job={'id':1,'generation':1,'phase':'draft','progress':0,'message':'Náhled připraven'}
def status():return {'printer':state,'generation':1,'instance':'test-instance','local':True,'language':'cs','web_busy':False,'accent':[120,50,150]}
with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM','/usr/bin/chromium'),headless=True,args=['--no-sandbox','--disable-dev-shm-usage'])
    page=browser.new_page(viewport={'width':1200,'height':900}); errors=[];page.on('pageerror',lambda e: errors.append(str(e)))
    def respond(route):
        req=route.request;u=urlparse(req.url);path=u.path;calls.append((req.method,path,u.query))
        if path=='/':return route.fulfill(body=(ROOT/'studio-original.html').read_text(),content_type='text/html',headers={'Content-Security-Policy':"default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"})
        if path=='/original.css':return route.fulfill(body=(ROOT/'studio-original.css').read_text(),content_type='text/css')
        if path=='/original.js':return route.fulfill(body=(ROOT/'studio-original.js').read_text(),content_type='text/javascript')
        if path=='/locale.js':return route.fulfill(body="window.InstaxDesktopLanguage='cs';",content_type='text/javascript')
        if path=='/docs':return route.fulfill(body='# REST API\n| Metoda | Cesta |\n|---|---|\n| GET | /status |',content_type='text/plain')
        if path=='/api/v1/firmware':return route.fulfill(json={'model':'SP-3','installed':'01.02','sources':[{'model':'SHARE','url':'https://www.instax.com/'}],'flash_supported':False})
        if path=='/api/v1/history':return route.fulfill(json={'entries':[{'id':'prior','outcome':'printed','thumbnail':False,'model':'SP-3','started':1,'width':800,'height':800,'source':'desktop'},{'id':'failed','outcome':'failed','thumbnail':False}], 'warning':None})
        if path=='/api/v1/session':return route.fulfill(json={'token':'test'})
        if path=='/api/v1/status':return route.fulfill(json=status())
        if path=='/api/v1/source-preview' or path.endswith('/preview') or '/proof/' in path:return route.fulfill(body=png,content_type='image/png')
        if path=='/api/v1/jobs' and req.method=='POST':return route.fulfill(json=job,status=201)
        if path=='/api/v1/jobs/1/print':job.update(phase='printed',progress=1,message='Tisk potvrzen');return route.fulfill(json=job,status=202)
        if path=='/api/v1/jobs/1':return route.fulfill(json=job)
        if path=='/api/v1/studio/action':return route.fulfill(json={'accepted':True},status=202)
        return route.fulfill(status=404,body='not found')
    page.route('http://127.0.0.1:8765/**',respond);page.goto('http://127.0.0.1:8765/#launch='+'a'*64)
    page.wait_for_function("document.querySelector('#message').textContent==='Čekám na tiskárnu'",timeout=8000)
    assert not errors,errors
    state.update(online=True,ready=True,printable=True,model='SP-3',width=800,height=800,film=7,firmware='01.02',battery_level=3,connection='USB')
    page.wait_for_function("document.querySelector('#connection').classList.contains('online')",timeout=6000)
    page.locator('#settings').click();page.locator('#settings-tab-storage').click();h1=page.locator('#settingsDialog').bounding_box()['height'];page.locator('#settings-tab-help').click();h2=page.locator('#settingsDialog').bounding_box()['height'];assert abs(h1-h2)<1;assert not page.locator('#settings-panel-help').evaluate('(p)=>p.inert');page.locator('#openApiDocs').click();page.locator('#apiDocsDialog .api-table').wait_for();page.locator('#apiDocsDialog [data-close]').click();page.locator('#openFirmware').click();page.locator('#fwSources a').wait_for();page.locator('#firmwareDialog [data-close]').click();page.locator('#next').click();page.locator('#file').set_input_files({'name':'test.png','mimeType':'image/png','buffer':png});page.wait_for_function("!document.querySelector('#next').disabled",timeout=6000)
    page.locator('#rotationNumber').fill('37.4');page.locator('#rotationNumber').press('Enter');page.locator('#edit-tab-presets').click();page.locator('[data-preset=vivid]').click();page.locator('#next').click();page.wait_for_function("!document.querySelector('#step2').hidden",timeout=6000)
    assert page.locator('#finalCanvas').evaluate('(c)=>Array.from(c.getContext("2d").getImageData(0,0,1,1).data)')==[70,140,210,255]
    page.locator('#print').click();page.locator('#confirmDialog button[value=yes]').click();page.wait_for_function("document.querySelector('#jobState').textContent==='Tisk byl potvrzen'",timeout=6000)
    page.wait_for_function("!document.querySelector('#step3').hidden && document.querySelector('#historyCount').textContent==='1'",timeout=6000)
    page.wait_for_function("document.querySelectorAll('#desktopHistoryItems .desktop-history-card').length===1",timeout=6000)
    assert len([c for c in calls if c[1].endswith('/print')])==1
    assert any('geometry=studio' in c[2] and 'rotate=37.4' in c[2] for c in calls if c[1]=='/api/v1/jobs')
    assert not errors,errors
    print('PASS: original UI startup, native status, model, original upload, preset, exact Rust mock proof, confirmation, single print request')
    browser.close()
