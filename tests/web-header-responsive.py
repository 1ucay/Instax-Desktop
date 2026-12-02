"""Layout regression: real Chromium engine, no printer or live server."""
import json,re,subprocess,tempfile,os
from pathlib import Path
root=Path(__file__).resolve().parents[1]
web=root/'assets/web'
browser=Path(os.environ.get('ProgramFiles(x86)',r'C:\Program Files (x86)'))/'Microsoft/Edge/Application/msedge.exe'
chrome=Path(os.environ.get("ProgramFiles",r"C:\Program Files"))/"Google/Chrome Dev/Application/chrome.exe"
if chrome.is_file():browser=chrome
assert browser.is_file(),browser
cases=[]
for html_name,css_name in [('studio-original.html','studio-original.css'),('index.html','style.css')]:
    source=(web/html_name).read_text(encoding='utf-8')
    header=re.search(r'<header\b.*?</header>',source,re.S).group()
    # Inline styles include the printer dialog button; preserve their cascade.
    inline='\n'.join(re.findall(r'<style\b[^>]*>(.*?)</style>',source,re.S))
    css=(web/css_name).read_text(encoding='utf-8')
    original=css.split('/* Responsive header: one full-width wizard row below the identity/actions. */')[0]
    for width in [360,480,800,1024,1200,1201,1440]:
        for old in [False]:
            doc='<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><style>'+(original if old else css)+'\n'+inline+'</style><body>'+header+'</body>'
            cases.append(dict(name=html_name,width=width,old=old,doc=doc))
script=r"""
const cases=CASES;
const result=[];
function rect(el){const r=el.getBoundingClientRect();return [r.x,r.y,r.width,r.height].map(v=>Math.round(v*10)/10)}
(async()=>{
 for(const c of cases){
  const f=document.createElement('iframe');f.style.cssText='display:block;border:0;width:'+c.width+'px;height:400px';f.srcdoc=c.doc;
  await new Promise(resolve=>{f.onload=resolve;document.body.append(f)});
  const d=f.contentDocument,w=f.contentWindow,h=d.querySelector('header'),n=h.querySelector('nav'),b=h.querySelector('.brand'),s=w.getComputedStyle(h);
  const hr=rect(h),nr=rect(n),br=rect(b);
  const buttons=[...n.querySelectorAll('button')].map(rect);
  const vertical=[...n.querySelectorAll('button')].every(b=>w.getComputedStyle(b).flexDirection==='column');
  const left=hr[0]+parseFloat(s.paddingLeft)+parseFloat(s.borderLeftWidth);
  const right=hr[0]+hr[2]-parseFloat(s.paddingRight)-parseFloat(s.borderRightWidth);
  const others=[...h.children].filter(x=>x!==n&&w.getComputedStyle(x).display!=='none').map(rect);
  const ok=vertical&&nr[1]>=Math.max(...others.map(r=>r[1]+r[3]))-.6&&Math.abs(nr[0]-left)<1&&Math.abs(nr[0]+nr[2]-right)<1&&Math.max(...buttons.map(r=>r[2]))-Math.min(...buttons.map(r=>r[2]))<2&&buttons.every(r=>Math.abs(r[1]-buttons[0][1])<1);
  result.push({name:c.name,width:c.width,old:c.old,ok,hr,nr,br,buttons,scroll:d.documentElement.scrollWidth});
  f.remove();
 }
 document.querySelector('#result').textContent=JSON.stringify(result);
})().catch(e=>{document.querySelector('#result').textContent='ERROR '+e});
"""
with tempfile.TemporaryDirectory(prefix='instax-header-test-') as tmp:
    path=Path(tmp)/'test.html'
    path.write_text('<!doctype html><meta charset=utf-8><pre id=result></pre><script>'+script.replace('CASES',json.dumps(cases,ensure_ascii=True))+'</script>',encoding='utf-8')
    import time,urllib.request
    from websockets.sync.client import connect
    profile=Path(tmp)/'profile'
    p=subprocess.Popen([str(browser),'--headless=new','--disable-gpu','--no-first-run','--disable-extensions','--disable-background-networking','--remote-debugging-port=0','--user-data-dir='+str(profile),'--window-size=1600,900',path.as_uri()],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        portfile=profile/'DevToolsActivePort'
        for _ in range(100):
            if portfile.exists():break
            time.sleep(.1)
        if not portfile.exists():
            raise SystemExit("SKIP: Chromium debugging port unavailable on this host")
        port=portfile.read_text().splitlines()[0]
        pages=json.load(urllib.request.urlopen('http://127.0.0.1:'+port+'/json/list',timeout=5))
        page=next(x for x in pages if x['type']=='page' and 'test.html' in x.get('url',''))
        with connect(page['webSocketDebuggerUrl'],open_timeout=5) as ws:
            for i in range(1,101):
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
    for r in results:
        if r['old']:continue
        assert r['ok'] and r['scroll']<=r['width']+1,r
        print(r['name'],r['width'],'OK',r['nr'])
print('All responsive layout cases passed')
