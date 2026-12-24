# SPDX-License-Identifier: MIT
"""Published idle noise of one-bit modulators, used as targets by fit.py: 20 Hz to 20 kHz in dB, then dB per Hz, both against the 0 dBFS sine.
Which published one is the target of which of ours stands in docs/dsp/dsd-follow-notes.md."""
import numpy as np
# SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026, engine 6.2.3, CC BY 4.0, https://sautium.net/hqplayer/atlas/
RATE={128:5.6448e6,256:11.2896e6,512:22.5792e6}
K=1e3
F256=[50*K,100*K,200*K,500*K,1000*K]; F128=[25*K,50*K,100*K,200*K,500*K]
MASK={
'five-follow-deep':{256:(-183.3,[-167.1,-135.8,-106.3,-80.2,-67.9]),512:(-194.1,[-206.4,-169.6,-138.3,-100.4,-82.3])},
'seven-follow-wide':{128:(-151.7,[-184.9,-169.8,-103.4,-72.3,-64.6]),256:(-154.1,[-188.0,-172.8,-106.5,-76.2,-67.6]),512:(-161.0,[-200.2,-191.0,-175.7,-98.0,-79.1])},
'seven-follow-deep':{256:(-189.4,[-209.6,-140.7,-107.6,-76.8,-67.7]),512:(-221.8,[-216.3,-212.6,-143.7,-98.2,-79.8])},
'five-follow':{128:(-133.3,[-170.2,-144.0,-105.1,-81.7,-64.9]),256:(-156.9,[-173.4,-141.8,-107.3,-80.3,-67.9]),512:(-160.4,[-194.0,-176.4,-144.9,-100.9,-83.3])},
'seven-follow':{128:(-160.2,[-197.8,-150.7,-98.4,-75.1,-64.4]),256:(-166.7,[-215.0,-156.5,-101.3,-76.7,-67.5]),512:(-172.0,[-229.4,-218.1,-159.7,-91.5,-79.7])}}
# Published audio-band noise under a 997 Hz tone at -3 dBFS (same atlas, tables of tones). For the two deep forms the atlas
# only gives an upper bound, its measuring floor; there the idle figure plus 3 dB, the growth seen in the other forms.
TONE={'five-follow-deep':{256:-180.3,512:-191.1},'seven-follow-wide':{128:-148.9,256:-151.2,512:-158.1},
'seven-follow-deep':{256:-186.4,512:-218.8},'five-follow':{128:-129.0,256:-152.4,512:-156.0},'seven-follow':{128:-157.3,256:-163.8,512:-169.2}}
def freqs(r): return np.array(F128 if r==128 else F256)
