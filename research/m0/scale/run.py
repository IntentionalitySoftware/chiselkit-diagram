import time,os,resource,subprocess as sp,json,re,sys,pathlib,statistics,signal
os.chdir(pathlib.Path(__file__).parent)
def preflight():
    pct=int(re.search(r'(\d+)%',sp.check_output(['memory_pressure','-Q'],text=True))[1])
    busy=[x.split()[-1].split('/')[-1] for x in sp.check_output(['ps','-axo','pcpu,comm'],text=True).splitlines()[1:] if re.search(r'/(?:cargo|rustc|wasm-opt|workerd|esbuild|clang|ld)$',x) or (x.endswith('node') and float(x.split()[0])>60)]
    if pct<30 or busy:sys.exit(f"defer: {pct}% pressure headroom, busy={busy}")
    return pct
def limits():
    os.nice(5)
    resource.setrlimit(resource.RLIMIT_CPU,(10,11))
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))
def run(kind,n,key):
    file=pathlib.Path(f'{kind}-{n}-{key}.json')
    if file.exists():return
    free=preflight()
    t=time.monotonic()
    status="ok"
    peak=0
    with open('out.tmp','w') as out,open('err.tmp','w') as err:
        p=sp.Popen(['node','--max-old-space-size=320','--wasm-max-mem-pages=2048','sweep.ts',key,kind,str(n)],stdout=out,stderr=err,preexec_fn=limits)
        last=t
        while p.poll() is None:
            now=time.monotonic()
            rss=sp.run(['ps','-o','rss=','-p',str(p.pid)],text=True,capture_output=True).stdout.strip()
            peak=max(peak,int(rss or 0)*1024)
            if now-t>12:status="wall timeout"
            elif peak>512*2**20:status="RSS watchdog"
            elif now-last>1:
                last=now
                if int(re.search(r'(\d+)%',sp.check_output(['memory_pressure','-Q'],text=True))[1])<30:status="pressure"
            if status!="ok":
                p.kill()
                p.wait()
                break
            time.sleep(.055)
    wall=time.monotonic()-t
    if p.returncode and status=="ok":status="CPU cap" if p.returncode==-signal.SIGXCPU else "exit "+str(p.returncode)
    lines=[json.loads(x) for x in pathlib.Path('out.tmp').read_text().splitlines()]
    rows=[x for x in lines if 'ms' in x]
    peak=max([peak]+[x['peakRss'] for x in rows])
    if len(rows)<6 and status=="ok":status="short"
    stable=len({x['sha256'] for x in rows})==1 if len(rows)>1 else None
    med=statistics.median([x['ms'] for x in rows[1:]]) if len(rows)>1 else None
    err=pathlib.Path('err.tmp').read_text()[:700].replace(str(pathlib.Path.cwd().parent),'SCRATCH')
    d=dict(kind=kind,n=n,key=key,free=free,wallSeconds=wall,peakRss=peak,status=status,stable=stable,medianMs=med,events=lines,error=err)
    file.write_text(json.dumps(d,indent=2))
    print(kind,n,key,status,len(rows),round(med or 0,2),round(peak/2**20,1),stable,err[:90],flush=True)
    if status=="pressure":sys.exit("pressure")
for kind,n in [('mesh',250),('mesh',500),('mesh',1000),('mixed',500),('tree',2500)]:
    for key in ['du','dagre','md']:run(kind,n,key)
