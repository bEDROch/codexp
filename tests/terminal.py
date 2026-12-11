"""Smoke test on a private tmux socket. Invokes only fixture commands."""
import os, subprocess, tempfile, time, sys, shlex
from pathlib import Path
lang=sys.argv[2] if len(sys.argv)>2 else 'en'
assert lang in ('en','it')
binary=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)
    for name,code in {
        'codex':'''case "$1" in
            --version) echo "codex-cli 0.177.1";;
            app-server) echo '{"status":"running","appServerVersion":"0.177.1","managedCodexVersion":null}';;
            doctor) echo "DIAGNOSI TEST";;
            plugin) echo '{"installed":[{"name":"ESEMPIO PLUGIN","enabled":true}]}';;
            *) echo "HELP $*";;
            esac''',
        'codex-update':'''echo "CALL $*" >> "$PWD/calls"
            test -t 0 && test -t 1 || exit 2
            echo "CONFERMA NATIVA"
            read -r x
            echo "$x" >> "$PWD/calls"'''
    }.items():
        p=d/name
        p.write_text('#!/bin/sh\n'+code+'\n')
        p.chmod(0o700)
    def tm(*a):
        return subprocess.check_output(['tmux','-S',str(d/'session'),*a],text=True,cwd=d)
    def keys(*a):
        tm('send-keys','-t','test',*a)
    def wait(t):
        for _ in range(60):
            time.sleep(.075)
            screen=tm('capture-pane','-pt','test')
            if t in screen: return
        raise AssertionError((t,screen))
    tm('new-session','-d','-s','test','-x','75','-y','29',
       'env CODEXP_LANG='+lang+' PATH='+shlex.quote(tmp+':/usr/bin:/bin')+' '+shlex.quote(str(binary)))
    try:
        wait('Server senza versione' if lang=='it' else 'No managed version')
        keys('/schema','Enter')
        wait('--output-schema')
        keys('3','Down','Enter')
        wait('ESEMPIO PLUGIN')
        keys('4','Enter')
        wait('DIAGNOSI TEST')
        keys('5','Down','Down','Enter')
        wait('Conferma' if lang=='it' else 'Confirm')
        keys('Escape')
        time.sleep(.3)
        assert not (d/'calls').exists()
        keys('Enter')
        wait('Conferma' if lang=='it' else 'Confirm')
        keys('s' if lang=='it' else 'y')
        wait('CONFERMA NATIVA')
        keys('prova','Enter')
        wait('Premi Invio' if lang=='it' else 'Press Enter to return')
        keys('Enter')
        wait('Codex Experience')
        assert (d/'calls').read_text().splitlines()==['CALL ','prova']
        tm('resize-window','-t','test','-x','130','-y','36')
        keys('6','Down','Enter')
        wait('HELP agents --help')
        print('OK 75×29 / 130×36 · search, plugin, doctor, cancel, confirm, return, help')
    finally:
        tm('kill-server')
