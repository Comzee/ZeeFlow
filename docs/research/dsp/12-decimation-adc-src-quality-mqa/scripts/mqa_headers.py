#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Datasync headers of MQA files.  Usage: python3 mqa_headers.py DIR      (FLAC files, whole or cut short)
Marker: 4-bit packet type 5 then the 36-bit magic 0x11319207d, i.e. the 40-bit word 0x11319207d5 sent least significant bit first, in
bit p (0 = LSB) of L xor R; all 24 positions are searched.  Printed: file, seconds read, (p, hits, [stream_pos_flag, pad, orig_rate, src_rate,
render_filter, unknown, render_bitdepth, unknown, auth_info, auth_level, item_count]), encoder tags.  Field order from Rullgard's mqa.rst.
Computed here."""
import glob,subprocess,sys,numpy as np
M=0x11319207d5
def scan(x):
    z=x[:,0]^x[:,1]
    for pos in range(0,24):
        b=((z>>pos)&1).astype(np.uint8)
        pat=np.array([(M>>i)&1 for i in range(40)],np.uint8)
        s=(b*2-1).astype(np.float32)
        # quick prefilter by packing 16 bits
        w=np.zeros(len(b)-40,np.uint32)
        for i in range(24): w|=b[i:i+len(w)].astype(np.uint32)<<i
        h=[k for k in np.flatnonzero(w==(M&0xffffff)) if np.array_equal(b[k:k+40],pat)]
        if h:
            k=h[min(1,len(h)-1)]; p=k+40; v=[]
            for n in (1,1,5,5,5,2,2,4,4,4,7):
                v.append(int(sum(int(b[p+j])<<j for j in range(n)))); p+=n
            return pos,len(h),v
    return None
for f in sorted(glob.glob(sys.argv[1]+"/*")):
    r=subprocess.run(["ffmpeg","-v","quiet","-i",f,"-f","s32le","-"],capture_output=True).stdout
    i=subprocess.run(["ffprobe","-v","quiet","-show_entries","stream=sample_rate,bits_per_raw_sample:format_tags","-of","default=nw=1",f],capture_output=True,text=True).stdout.split("\n")
    s=np.frombuffer(r[:len(r)//8*8],"<i4").reshape(-1,2)>>8
    if len(s)<4000: print(f.split("/")[-1],"no audio",len(s),i[:3]); continue
    t=[l for l in i if any(q in l.upper() for q in ("MQA","ENCODER","ORIGINAL","RATE","BITS"))]
    print(f.split("/")[-1],round(len(s)/44100.,1),scan(s),t,flush=True)
