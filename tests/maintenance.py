"""Offline npm, daemon and CLI fixtures for the Rust unit-test harness."""
import fcntl
import json
import os
from pathlib import Path
import pty
import subprocess
import sys
import tempfile
import time
import uuid

HARNESS = sys.argv[1]
FAKE = r'''#!/usr/bin/python3
import json,os,sys,shutil,subprocess
from pathlib import Path
root=Path.home()
fault=os.getenv('FAULT')
args=sys.argv[1:]
def write(p,data):
    p.parent.mkdir(parents=True,exist_ok=True)
    p.write_text(json.dumps(data))
def metadata(v):
    return dict(version=v,dist=dict(integrity="sha512-"+"a"*86+"==",
        tarball="https://registry.npmjs.org/@openai/codex/-/codex-"+v+".tgz"))
if sys.argv[0].endswith("fixture-npm"):
    assert "--registry" in args and "https://registry.npmjs.org/" in args
    assert "NODE_OPTIONS" not in os.environ and os.getenv("npm_config_userconfig")=="/dev/null"
    if args[0]=="view":
        version=args[1].split("@")[-1]
        if version=="latest":
            print(json.dumps({"beta":"1.3.0-beta","ambiguous":["1.2.0","1.3.0"]}.get(fault,["1.2.0"])))
        else:
            if fault=="unavailable":sys.exit(1)
            print(json.dumps(metadata(version)))
    else:
        assert args[0]=="install" and "--ignore-scripts" in args
        stage=Path(args[args.index("--prefix")+1])
        pkg="node_modules/@openai/codex"
        platform=(pkg+"/" if fault=="nested" else "")+pkg+"-linux-x64"
        entries={}
        for key,ver,leaf in [(pkg,"1.2.0","bin/codex.js"),(platform,"1.2.0-linux-x64","vendor/x86_64-unknown-linux-musl/bin/codex")]:
            d=metadata(ver)["dist"]
            entries[key]=dict(version=ver,integrity=d["integrity"],resolved=d["tarball"])
            out=stage/key/leaf
            out.parent.mkdir(parents=True)
            shutil.copy(root/("native" if key==platform else "mock"),out)
        if fault=="integrity":entries[platform]["integrity"]="bad"
        if fault=="changed":write(root/".codex/app-server-daemon/settings.json",{})
        write(stage/"package-lock.json",dict(packages=entries))
    sys.exit()
exe=Path(sys.argv[0]).resolve()
ver="1.2.0" if "stage" in exe.parts or os.getenv("STAGED")=="1.2.0" else "1.0.0"
if args==["--version"]:
    print("codex-cli "+ver)
    sys.exit()
if args[-2:]==["--listen","unix://"]:
    binary=next(exe.parents[4].glob("**/vendor/*/bin/codex"))
    os.execv(binary,[str(binary)]+args)
daemon=root/".codex/packages/app-server-daemon/current/bin/codex"
pid=root/".codex/app-server-daemon/daemon.pid"
if args==["app-server","daemon","version"]:
    server=(root/"version").read_text()
    print(json.dumps(dict(cliVersion=ver,appServerVersion="1.1.0" if fault=="divergent" else server,
        managedCodexVersion=server if daemon.exists() else None,status="running",backend="pid",
        managedCodexPath=str(daemon),socketPath=str(root/".codex/app-server-control/app-server-control.sock"))))
elif args in (["app-server","daemon","restart"],["app-server","daemon","update","--from-cli","--yes"]):
    assert "stage" not in (root/".local/bin/codex").resolve().parts
    if args[2]=="update":(root/"version").write_text(ver)
    if fault!="pid":
        write(pid,dict(pid=int((root/"newpid").read_text())))
elif args==["app-server","daemon","start"]:
    if fault=="start":sys.exit(1)
else:sys.exit(1)
'''
# A real, private Unix socket and real kernel peer IDs exercise the pidfd path.
NATIVE = r'''
#include <unistd.h>
#include <sys/un.h>
#include <sys/socket.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    char path[512],exe[512]={0};
    if (readlink("/proc/self/exe",exe,511)<0) return 2;
    char *v=strstr(exe,"/stage/")?"1.2.0":"1.0.0";
    if (argc==2 && !strcmp(argv[1],"--version")) {printf("codex-cli %s\n",v);return 0;}
    if (argc>2 && !strcmp(argv[2],"daemon")) {
        snprintf(path,sizeof(path),"%s/mock",getenv("HOME"));
        setenv("STAGED",v,1);execv(path,argv);return 3;
    }
    if (chdir(getenv("HOME"))) return 4;
    int s=socket(AF_UNIX,SOCK_STREAM,0);
    struct sockaddr_un a={.sun_family=AF_UNIX,.sun_path=".codex/app-server-control/app-server-control.sock"};
    unlink(a.sun_path);
    if(bind(s,(struct sockaddr*)&a,sizeof(a)) || listen(s,16))return 5;
    FILE *f=fopen("version","w");fprintf(f,"%s",v);fclose(f);
    f=fopen("running","w");fprintf(f,"%d",getpid());fclose(f);
    alarm(60);
    for (;;) {int c=accept(s,NULL,NULL);if(c<0)return 6;close(c);}
}
'''

def invoke(home, action, answers="", fault="", request=""):
    env=dict(os.environ, HOME=str(home), CODEXP_TEST_LAB=str(home), LAB_ACTION=action,
             FAULT=fault, LAB_REQUEST=request, PATH=f"{home}/.local/bin:{home}/bin",
             NODE_OPTIONS="invalid")
    master,slave=pty.openpty()
    try:
        with subprocess.Popen([HARNESS,"--exact","update::maintenance_lab","--nocapture"],
                              stdin=slave,stdout=slave,stderr=slave,env=env,cwd=home) as child:
            if answers:
                os.write(master,answers.encode())
            try:
                child.wait(12)
            except subprocess.TimeoutExpired:
                child.kill()
                raise
            os.close(slave)
            slave=None
            chunks=[]
            while True:
                try:
                    data=os.read(master,4096)
                except OSError:
                    break
                if not data:break
                chunks.append(data)
            out=b''.join(chunks).decode()
            assert child.returncode==0 and ("RESULT=" in out or "ERROR=" in out),out
            return out
    finally:
        os.close(master)
        if slave is not None:os.close(slave)

def setup(base, personal=True):
    home=base/uuid.uuid4().hex[:8]
    (home/'.local/bin').mkdir(parents=True)
    for name in ['fixture-npm','mock']:
        (home/name).write_text(FAKE)
        (home/name).chmod(0o700)
    (home/'bin').mkdir()
    (home/'native').hardlink_to(base/'native')
    (home/'bin/codex').hardlink_to(base/'native')
    cli=home/'.local/bin/codex'
    if personal:
        script=home/'.local/lib/node_modules/@openai/codex/bin/codex.js'
        script.parent.mkdir(parents=True)
        script.hardlink_to(home/'mock')
        cli.symlink_to(script)
    return home,cli,home/'.local/state/codex-update'

def foreground(base):
    home,cli,state=setup(base,False)
    assert 'RESULT=0' in invoke(home,'latest') and not state.exists()
    (home/'.codex').mkdir()
    assert 'RESULT=4' in invoke(home,'latest','n\n') and not cli.exists()
    assert 'RESULT=4' in invoke(home,'latest','y\nyes\n') and not cli.exists()
    out=invoke(home,'latest','y\nno\n')
    assert 'RESULT=0 SUCCEEDED' in out and cli.is_symlink(),out
    assert 'UP_TO_DATE' in invoke(home,'latest')
    assert 'UP_TO_DATE' in invoke(home,'status')
    assert 'FAILED' in invoke(home,'1.0.0')
    assert (home/'bin/codex').samefile(base/'native')
    for fault in ('beta','ambiguous','unavailable','integrity','changed','nested'):
        home,cli,state=setup(base)
        old=cli.readlink()
        out=invoke(home,'latest','no\n',fault)
        assert ('SUCCEEDED' if fault=='nested' else 'FAILED') in out,out
        assert (cli.readlink()==old)==(fault!='nested')
    home,cli,state=setup(base,False)
    cli.write_text("preserve")
    assert 'ERROR=' in invoke(home,'latest') and cli.read_text()=='preserve'
    (home/'bin/codex').unlink()
    cli.unlink()
    assert 'RESULT=0' in invoke(home,'latest') and not state.exists()

def detached(home,work,ident):
    # Optional integration check with a real user manager, still using only fixtures.
    request=work/'request.json'
    request.write_text(json.dumps(dict(json.loads(request.read_text()),engine='codexp')))
    unit=f'codexp-update-{ident}.service'
    subprocess.run(['/usr/bin/systemd-run','--user','--no-block','--quiet','--unit',unit,
                    '--property=Type=oneshot','--property=KillMode=process','--property=TimeoutStartSec=40',
                    '--property=UMask=0077','--setenv=PATH=/usr/bin:/bin',f'--setenv=CODEXP_TEST_LAB={home}',
                    f'--setenv=LAB_REQUEST={ident}','--setenv=LAB_ACTION=worker','--',
                    HARNESS,'--exact','update::maintenance_lab','--nocapture'],check=True)
    for _ in range(100):
        if (work/'receipt.json').exists():
            state=json.loads((work/'receipt.json').read_text())['status']
            if state=='WAITING_CONFIRMATION':break
            assert state=='RUNNING',state
        time.sleep(.1)
    out=invoke(home,'status')
    assert 'RESULT=3 WAITING_CONFIRMATION' in out,out
    assert 'RESULT=4' in invoke(home,'confirm','yes\n')
    assert not (work/'no-open-chats').exists()
    out=invoke(home,'confirm','no\n')
    assert 'RESULT=0 SUCCEEDED' in out,out
    print('OK · systemd user service, status, defer, confirm, verify')
    return out

def managed(base,pids):
    for fault in ('','start','pid','divergent','busy','restart','disabled','latest','wrong-exe'):
        home,cli,state=setup(base)
        old=cli.readlink()
        ident=uuid.uuid4().hex
        work=state/ident
        work.mkdir(parents=True)
        daemon=home/'.codex/packages/app-server-daemon/current/bin/codex'
        daemon.parent.mkdir(parents=True)
        daemon.symlink_to('/usr/bin/sleep' if fault!='wrong-exe' else '/usr/bin/true')
        folder=home/'.codex/app-server-daemon'
        folder.mkdir()
        (folder/'settings.json').write_text(json.dumps(dict(updater=dict(autoUpdateEnabled=fault=='disabled'))))
        (folder/'daemon.pid').write_text(json.dumps(dict(pid=pids[0])))
        (home/'newpid').write_text(str(pids[1]))
        (home/'version').write_text('1.0.0')
        target,action={'restart':('1.0.0','restart-check'),'latest':(None,'latest-update')}.get(fault,('1.2.0','paired-update'))
        (work/'request.json').write_text(json.dumps(dict(executor="fixture",id=ident,target=target,action=action,requested=time.time())))
        background=fault=='latest' and '--systemd' in sys.argv
        if not background:(work/'no-open-chats').touch()
        with (state/'update.lock').open('a') as lock:
            if fault=='busy':fcntl.flock(lock,fcntl.LOCK_EX)
            out=detached(home,work,ident) if background else invoke(home,'worker',fault=fault,request=ident)
        expected={'':'SUCCEEDED','latest':'SUCCEEDED','restart':'SUCCEEDED','busy':'BUSY'}.get(fault,'FAILED')
        receipt=json.loads((work/'receipt.json').read_text())
        assert receipt['status']==expected,(fault,out,receipt)
        assert (cli.readlink()!=old)==(fault in ('','latest'))
        assert expected in invoke(home,'status')
        assert 'ERROR=' in invoke(home,'worker',request=ident)
        if fault=='restart':assert not (work/'stage').exists()

def direct(base):
    home,cli,state=setup(base,False)
    (home/'.codex/app-server-control').mkdir(parents=True)
    proc=subprocess.Popen([home/'bin/codex','-c','features.code_mode_host=true','app-server','--listen','unix://'],
                          env=dict(os.environ,HOME=str(home)))
    try:
        for _ in range(100):
            if (home/'running').exists():break
            time.sleep(.01)
        assert proc.poll() is None
        out=invoke(home,'latest','y\nno\nn\n')
        assert 'DEFERRED' in out and proc.poll() is None and cli.is_symlink(),out
        out=invoke(home,'restart','s\n')
        assert 'SUCCEEDED' in out and proc.wait(1)==-15,out
        assert (home/'version').read_text()=='1.2.0'
    finally:
        if proc.poll() is None:proc.terminate()
        proc.wait()
        if (home/'running').exists():
            pid=int((home/'running').read_text())
            exe=Path(f'/proc/{pid}/exe')
            if exe.exists() and exe.resolve().is_relative_to(state) and exe.samefile(base/'native'):
                os.kill(pid,15)

with tempfile.TemporaryDirectory(dir='/tmp') as tmp:
    os.umask(0o077)
    base=Path(tmp)
    subprocess.run(['/usr/bin/cc','-x','c','-','-o',base/'native'],input=NATIVE,text=True,check=True)
    foreground(base)
    procs=[subprocess.Popen(['/usr/bin/sleep','90']) for _ in range(2)]
    try:
        managed(base,[p.pid for p in procs])
    finally:
        for p in procs:
            p.terminate()
            p.wait()
    direct(base)
    print("OK · foreground, detached worker, legacy receipts, direct socket restart")
