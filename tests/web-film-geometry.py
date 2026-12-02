"""Verify actual CSS layout using Chromium, without connecting a printer."""
import json,re,subprocess,tempfile,os,time,urllib.request
from pathlib import Path
from websockets.sync.client import connect
root=Path(__file__).resolve().parents[1]
web=root/'assets/web'
browser=Path(os.environ.get('ProgramFiles(x86)',r'C:\Program Files (x86)'))/'Microsoft/Edge/Application/msedge.exe'
chrome=Path(os.environ.get("ProgramFiles",r"C:\Program Files"))/"Google/Chrome Dev/Application/chrome.exe"
if chrome.is_file():browser=chrome
assert browser.is_file(),browser
cases=[]
for name,css_name,cls in [('studio-original.html','studio-original.css','frame'),('index.html','style.css','film-frame')]:
    source=(web/name).read_text(encoding='utf-8')
    inline='\n'.join(re.findall(r'<style\b[^>]*>(.*?)</style>',source,re.S))
    css=(web/css_name).read_text(encoding='utf-8')
    for viewport in [320,480,800,1440]:
        for model,fw,iw,rw,rh in [('mini',54,46,600,800),('square',72,62,800,800),('wide',108,99,1260,840)]:
            for mode in ['editor','print','history'] if cls=='frame' else ['editor','print']:
                id='filmFrame' if mode=='editor' and cls=='frame' else 'historyFrame' if mode=='history' else 'live-film' if mode=='editor' else 'final-film'
                element=f'<canvas id="preview" width="{rw}" height="{rh}"></canvas><div class="gridlines"></div>' if mode=='editor' else f'<img id="historyPhoto" width="{rw}" height="{rh}">' if mode=='history' else f'<canvas id="finalCanvas" width="{rw}" height="{rh}"></canvas>'
                frame=f'<div id="{id}" class="{cls}" data-film="{model}">{element}</div>'
                stage='stage' if cls=='frame' else 'film-stage'
                doc=f'<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><style>{css}\n{inline}</style><main><div class="{stage}">{frame}</div></main>'
                cases.append(dict(name=name,viewport=viewport,model=model,fw=fw,iw=iw,mode=mode,doc=doc))
script=r"""
const cases=CASES,result=[];
(async()=>{
 for(const c of cases){
  const f=document.createElement('iframe');f.style.cssText='display:block;border:0;width:'+c.viewport+'px;height:900px';f.srcdoc=c.doc;
  await new Promise(resolve=>{f.onload=resolve;document.body.append(f)});
  const d=f.contentDocument,w=f.contentWindow,frame=d.querySelector('.frame,.film-frame'),image=frame.querySelector('canvas,img');
  const r=frame.getBoundingClientRect(),p=image.getBoundingClientRect(),scale=r.width/c.fw;
  const expected=[c.fw,86,c.iw,62,(c.fw-c.iw)/2,7.5,16.5].map(x=>x*scale);
  const actual=[r.width,r.height,p.width,p.height,p.left-r.left,p.top-r.top,r.bottom-p.bottom];
  const error=Math.max(...actual.map((x,i)=>Math.abs(x-expected[i])));
  result.push({name:c.name,viewport:c.viewport,model:c.model,mode:c.mode,error,actual,expected});
  f.remove();
 }
 document.querySelector('#result').textContent=JSON.stringify(result);
})().catch(e=>{document.querySelector('#result').textContent='ERROR '+e});
"""
with tempfile.TemporaryDirectory(prefix='instax-film-test-') as tmp:
    path=Path(tmp)/'test.html';path.write_text('<!doctype html><meta charset=utf-8><pre id=result></pre><script>'+script.replace('CASES',json.dumps(cases,ensure_ascii=True))+'</script>',encoding='utf-8')
    profile=Path(tmp)/'profile'
    p=subprocess.Popen([str(browser),'--headless=new','--disable-gpu','--no-first-run','--disable-extensions','--disable-background-networking','--remote-debugging-port=0','--user-data-dir='+str(profile),'--window-size=1600,900',path.as_uri()],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        portfile=profile/'DevToolsActivePort'
        for _ in range(100):
            if portfile.exists():break
            time.sleep(.1)
        if not portfile.exists():raise SystemExit('SKIP: Chromium debugging port unavailable')
        port=portfile.read_text().splitlines()[0]
        pages=json.load(urllib.request.urlopen('http://127.0.0.1:'+port+'/json/list',timeout=5))
        page=next(x for x in pages if x['type']=='page' and 'test.html' in x.get('url',''))
        with connect(page['webSocketDebuggerUrl'],open_timeout=5) as ws:
            for i in range(1,151):
                ws.send(json.dumps(dict(id=i,method='Runtime.evaluate',params=dict(expression="document.querySelector('#result')?.textContent||''",returnByValue=True))))
                while True:
                    message=json.loads(ws.recv(timeout=5))
                    if message.get('id')==i:break
                value=message.get('result',{}).get('result',{}).get('value','')
                if value:break
                time.sleep(.1)
            assert value.startswith('['),value
            results=json.loads(value)
            ws.send(json.dumps(dict(id=999,method='Browser.close')))
    finally:
        if p.poll() is None:
            try:p.wait(timeout=5)
            except subprocess.TimeoutExpired:p.terminate();p.wait(timeout=5)
    assert len(results)==len(cases)
    bad=[r for r in results if r['error']>0.6]
    for r in bad:print('FAIL',r)
    assert not bad, f'{len(bad)} geometry errors'
    print('PASS:',len(results),'Chromium film geometry checks, maximum CSS pixel deviation:',round(max(r['error'] for r in results),4))
