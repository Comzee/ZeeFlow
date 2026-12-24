# SPDX-License-Identifier: MIT
"""What each ADC adds to a Gustard-R26-like output, what is visible, and how long a capture must be.
R26: 5.0 V rms full scale balanced. Its AES17 dynamic range reads 116.1/116.7 dB unweighted and 116.0/116.8 dB with A-weighting (read from L7Audiolab's
graphs). White noise would differ by 2.05 dB between the two, so the residue is not plain white noise, or a second weighting was active: section 0.
Two cases are carried through: 'high' = 116.4 dB, all of it noise (upper bound); 'low' = 121 dB (estimate if distortion makes up most of the residue)."""
import numpy as np
db=lambda r:20*np.log10(r)
FS=5.0; HI=FS/10**(116.4/20); LO=FS/10**(121/20); dac=HI      # V rms in 20 kHz
f=np.arange(20.,20000.,5.)
Af=lambda f:(12194**2*f**4)/((f*f+20.6**2)*np.sqrt((f*f+107.7**2)*(f*f+737.9**2))*(f*f+12194**2))*10**(2/20)
def i468(f): h1=-4.737338981378384e-24*f**6+2.043828333606125e-15*f**4-1.363894795463638e-7*f**2+1; h2=1.306612257412824e-19*f**5-2.118150887518656e-11*f**3+5.559488023498642e-4*f; return 1.246332637532143e-4*f/np.hypot(h1,h2)
c2=i468(f)/i468(2000.)
P=lambda w:10*np.log10(np.mean(w**2))
print("0. weighting of white noise, 20 Hz-20 kHz: A %.2f dB, CCIR-2k (the analyser's default) %.2f dB, A on top of CCIR-2k %.2f dB more"%(P(Af(f)),P(c2),P(Af(f)*c2)-P(c2)))
for a,n in ((.0,'all noise'),(.7,'70 % distortion at 2-5 kHz')): print("   A-weighted minus unweighted, %s: %.2f dB"%(n,10*np.log10((1-a)*10**(P(Af(f))/10)+a*np.mean(Af(np.linspace(2000,5000,50))**2))))
for n,v in (('high case',HI),('low case',LO)): print("R26 noise in 20 kHz, %s: %.2f uV rms, density %.1f nV/rtHz (if white)"%(n,v*1e6,v/np.sqrt(20000)*1e9))
adc={ # V rms noise in 20 kHz, from the cited specs (A-weighted converted by +2 dB, section 0)
 'Cosmos ADC DM, 5.3 V range, stereo, grade B (126 dBA)':5.3/10**(124/20),
 'Cosmos ADC DM, 5.3 V range, mono, grade B (129 dBA)':5.3/10**(127/20),
 'RME ADI-2 Pro, +19 dBu range (120 dB unw.)':0.7746*10**(19/20)/10**(120/20),
 'Focusrite Scarlett 2i2 4th gen, +22 dBu (115.5 dBA)':0.7746*10**(22/20)/10**(113.5/20),
 'MOTU M4 line input, +18 dBu (115 dBA)':0.7746*10**(18/20)/10**(113/20),
 'QA403, full scale 18 dBV (table 3)':6.1e-6,
 'QA403, full scale 24 dBV (table 3)':71.4e-6,
 'APx555B, spec 1.0 uV (low range / notch path)':1.0e-6,
 'Cosmos ADC behind APU notch (0.95 uV A -> 1.2 uV)':1.2e-6}
print("\n1. instrument noise against the DAC's own (20 kHz)")
for k,v in adc.items():
    print("  %-56s %6.2f uV  reads high by %5.2f dB (high case), %5.2f dB (low case)"%(k,v*1e6,10*np.log10(1+(v/HI)**2),10*np.log10(1+(v/LO)**2)))
print("\n2. flat TPDF at 705.6k against the DAC's own noise (white to 352.8 kHz assumed)")
for b in (24,20,16):
    tot=db(2.0**-(b-1)*0.5/np.sqrt(.5)); inb=tot+10*np.log10(20000/352800); v=FS*10**(inb/20)
    print("  TPDF %d bit   in 0-20 kHz %7.1f dBFS = %8.3f uV; raises the audio band by %.4f dB (low case %.4f)"%(b,inb,v*1e6,10*np.log10(1+(v/HI)**2),10*np.log10(1+(v/LO)**2)))
print("\n3. capture length to resolve a change of D dB in a noise band B (3 sigma, two equal captures)")
for D in (1,0.5,0.1,0.02):
    for B in (1000,20000,100000):
        K=2*(3*4.343/D)**2; print("  D %.2f dB, B %6d Hz: %9.2f s each"%(D,B,K/B))
print("\n4. a steady line below the noise: capture length for a 10 dB peak over the bin noise (BH4 window, ENBW 2)")
nt=np.sqrt(dac**2+adc['Cosmos ADC DM, 5.3 V range, stereo, grade B (126 dBA)']**2)/np.sqrt(20000)
for L in (-120,-130,-140,-150,-160):
    v=FS*10**(L/20); T=2.0*10*(nt/v)**2; print("  line %4d dBFS (%.3f uV): %10.3g s"%(L,v*1e6,T))
nt=np.hypot(HI,adc['Focusrite Scarlett 2i2 4th gen, +22 dBu (115.5 dBA)'])/np.sqrt(20000)
v=FS*10**(-122.2/20); print("  the C19 divider's line, -119.2 dBc on a -3 dBFS tone, through the Scarlett: %.2g s; twin-tone products at -100 dBc: %.2g s"%(20*(nt/v)**2,20*(nt/(FS*10**(-107/20)))**2))
print("\n5. cross-spectrum of two ADCs on one output: rejection of the ADCs' own noise after m averages, 5 log10(m)")
for m in (10,100,1000,10000): print("  m=%6d: %.0f dB"%(m,5*np.log10(m)))
rng=np.random.default_rng(3)
for m in (100,1000):
    n=400; z=lambda: (rng.normal(size=(n,m))+1j*rng.normal(size=(n,m)))/np.sqrt(2)
    c=0.1*z(); a=z(); b=z(); S=np.real(np.conj(a+c)*(b+c)).mean(1)
    print("  Monte Carlo, DUT 20 dB below each ADC, m=%d: mean %.4f (true 0.0100), 1 sigma per bin %.4f"%(m,S.mean(),S.std()))
print("   ES9822PRO stopband (data sheet): fast filters -96 to -115 dB from 0.54 fs = 415 kHz, slow ones -81 to -83 dB from 0.81 fs = 622 kHz at 768 kHz")
print("\n6. images of a 705.6k zero-order hold and where a 768k ADC would fold them")
for f in (1000,10000,20000):
    for im in (705600-f,705600+f):
        g=db(abs(np.sinc(im/705600))/np.sinc(f/705600)); al=abs(im-768000)
        print("  tone %5d: image %7d Hz at %.1f dBc; aliases to %6d Hz unless the ADC's filter stops it"%(f,im,g,al))
for f in (1000,20000):
    for im in (44100-f,44100+f,88200-f,352800-f):
        print("  44.1k NOS tone %5d: image %6d at %.1f dBc"%(f,im,db(abs(np.sinc(im/44100))/np.sinc(f/44100))))
