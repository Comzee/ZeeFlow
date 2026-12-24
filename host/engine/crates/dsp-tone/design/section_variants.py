#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Evidence for the tuning values in ../src/section.rs: copies the engine, changes one value at a time, and runs the
two sweeps of tests/design.rs (16,500 random sections from 10 Hz to 20 kHz; sections from 20 to 40 kHz at 44.1 kHz)."""
import os, re, shutil, subprocess, tempfile
engine=os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','..'))
C='const CUTS: [f64; 3] = [0.9 * PI, PI, 1.15 * PI];'; G='const GUARD_WEIGHTS: [f64; 3] = [0.03, 0.15, 0.007];'
variants=[('as shipped',[]),
 ('roots cut at 0.9 pi only',[(C,'const CUTS: [f64; 1] = [0.9 * PI];')]),
 ('roots cut at pi only',[(C,'const CUTS: [f64; 1] = [PI];')]),
 ('roots cut at 1.15 pi only',[(C,'const CUTS: [f64; 1] = [1.15 * PI];')]),
 ('guard weight 0.03 only',[(G,'const GUARD_WEIGHTS: [f64; 1] = [0.03];')]),
 ('guard weights 0.03, 0.15',[(G,'const GUARD_WEIGHTS: [f64; 2] = [0.03, 0.15];')]),
 ('no guard points in effect',[(G,'const GUARD_WEIGHTS: [f64; 1] = [0.0];')]),
 ('2 rounds instead of 4',[('for _ in 0..4 {','for _ in 0..2 {')]),
 ('12 rounds instead of 4',[('for _ in 0..4 {','for _ in 0..12 {')]),
 ('32 points instead of 64',[('const POINTS: usize = 64;','const POINTS: usize = 32;')])]
with tempfile.TemporaryDirectory() as tmp:
    new=os.path.join(tmp,'engine'); shutil.copytree(engine,new,ignore=shutil.ignore_patterns('target'))
    path=new+'/crates/dsp-tone/src/section.rs'; original=open(path).read()
    env=dict(os.environ,CARGO_TARGET_DIR=os.path.join(tmp,'target'),RUST_TEST_THREADS='1')
    print('variant                        worst error to 20 kHz, 11 rates            sections at 20-40 kHz, 44.1 kHz')
    for name,changes in variants:
        s=original
        for a,b in changes:
            assert a in s,a
            s=s.replace(a,b)
        open(path,'w').write(s)
        t=subprocess.run(['cargo','test','-p','dsp-tone','--test','design','--','--nocapture'],cwd=new,env=env,capture_output=True,text=True); out=t.stdout+t.stderr
        a=re.search(r'largest error ([\d.]+) dB: (\w+)',out); b=re.search(r'kHz: (median.*)',out)
        print(f'{name:30s} {a.group(1) if a else "?":>8s} dB ({a.group(2) if a else "?"})                 {b.group(1) if b else "?"}',flush=True)
