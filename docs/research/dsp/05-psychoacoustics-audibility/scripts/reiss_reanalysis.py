# SPDX-License-Identifier: MIT
"""Re-analysis of the per-study trial counts in Reiss (2016) Table 2C (computed here).

Pooled binomial and DerSimonian-Laird random-effects estimates of the proportion correct, with
leave-out sensitivity: without the two Meridian (Jackson) studies, without the three undithered
16-bit studies (Kanetada A/B, Mizumachi; Reiss marks them 'Type I' risk), and both.
Run: python3 reiss_reanalysis.py
"""
import math
from scipy import stats

# name: (correct, total)  -- Reiss 2016 JAES 64(6) Table 2C
T = {
    "Plenge1980": (1367, 2580), "Muraoka1981": (542, 1060), "Oohashi1991": (392, 800),
    "Yoshikawa1995": (85, 132), "Theiss1997": (38, 51), "Nishiguchi2003": (489, 920),
    "Hamasaki2004": (944, 1848), "Nishiguchi2005": (418, 864), "Repp2006": (42, 86),
    "Meyer2007": (276, 554), "Woszczyk2007": (54, 114), "Pras2010": (368, 707),
    "King2012": (34, 61), "KanetadaA2013": (62, 108), "KanetadaB2013": (135, 224),
    "Jackson2014": (585, 960), "Mizumachi2015": (86, 136), "Jackson2016": (819, 1440),
}


def pooled(d):
    k = sum(c for c, n in d.values()); n = sum(n for c, n in d.values())
    p = k / n
    pval = stats.binom.sf(k - 1, n, 0.5)
    return p, n, pval


def dersimonian_laird(d):
    ps, vs = [], []
    for c, n in d.values():
        p = c / n
        ps.append(p); vs.append(p * (1 - p) / n)
    w = [1 / v for v in vs]
    pf = sum(wi * pi for wi, pi in zip(w, ps)) / sum(w)
    q = sum(wi * (pi - pf) ** 2 for wi, pi in zip(w, ps))
    k = len(ps)
    c = sum(w) - sum(wi * wi for wi in w) / sum(w)
    tau2 = max(0.0, (q - (k - 1)) / c)
    wr = [1 / (v + tau2) for v in vs]
    pr = sum(wi * pi for wi, pi in zip(wr, ps)) / sum(wr)
    se = math.sqrt(1 / sum(wr))
    i2 = max(0.0, (q - (k - 1)) / q) if q > 0 else 0.0
    # Hartung-Knapp-Sidik-Jonkman interval (t with k-1 df; recommended when studies are few and unequal) and the
    # 95 % prediction interval for the true proportion of one new study (Higgins, Thompson, Spiegelhalter 2009)
    global HK, PI
    s2 = sum(wi * (pi - pr) ** 2 for wi, pi in zip(wr, ps)) / ((k - 1) * sum(wr))
    th = stats.t.ppf(0.975, k - 1) * math.sqrt(max(s2, 0)); HK = (pr - th, pr + th)
    tp = stats.t.ppf(0.975, k - 2) * math.sqrt(tau2 + se * se); PI = (pr - tp, pr + tp)
    return pf, pr, pr - 1.96 * se, pr + 1.96 * se, tau2, i2, q, k


def show(label, d):
    p, n, pv = pooled(d)
    pf, pr, lo, hi, tau2, i2, q, k = dersimonian_laird(d)
    print(f"{label:38s} k={k:2d} trials={n:6d} pooled={100*p:5.2f}% p={pv:.2e} | "
          f"fixed={100*pf:5.2f}% random={100*pr:5.2f}% [{100*lo:5.2f},{100*hi:5.2f}] I2={100*i2:4.1f}% | HKSJ [{100*HK[0]:5.2f},{100*HK[1]:5.2f}] prediction [{100*PI[0]:5.2f},{100*PI[1]:5.2f}]")


if __name__ == "__main__":
    show("all 18 (Reiss Table 2C)", T)
    noJ = {k: v for k, v in T.items() if not k.startswith("Jackson")}
    show("without Jackson 2014/2016 (Meridian)", noJ)
    undith = ("KanetadaA2013", "KanetadaB2013", "Mizumachi2015")
    noU = {k: v for k, v in T.items() if k not in undith}
    show("without undithered-16-bit studies", noU)
    noJU = {k: v for k, v in noJ.items() if k not in undith}
    show("without both", noJU)
    post2000 = {k: v for k, v in T.items() if int(k[-4:]) >= 2000}
    show("2000 and later only", post2000)
    noKB = {k: v for k, v in T.items() if k != "KanetadaB2013"}
    show("without Kanetada B (no rate change)", noKB)
    # The open Japanese journal version of Kanetada 2013 (Yamamoto, Kanetada, Mizumachi, J-STAGE jjiiae 1(2):52-57) states
    # 27 listeners x 2 = 54 judgements for A and 28 x 4 = 112 for B, half of Reiss's counts, with the same percentages.
    K = dict(T); K["KanetadaA2013"] = (31, 54); K["KanetadaB2013"] = (68, 112)
    show("all 18, Kanetada at 54 and 112 trials", K)
    print(f"  Kanetada A: 31/54 p = {stats.binom.sf(30, 54, 0.5):.3f} (Reiss 62/108 p = {stats.binom.sf(61, 108, 0.5):.3f}); "
          f"B: 67/112 = {100*67/112:.2f} %, 68/112 = {100*68/112:.2f} %, 135/224 = {100*135/224:.2f} % (the paper prints 60.3 %)")
    print("Nittono 2020 ABX (not in Reiss): mean 52.6 % of 38 x 16 = 608 trials, i.e. 320 correct")
    print(f"  pooled one-sided p = {stats.binom.sf(319, 608, 0.5):.3f}; 4 of 38 listeners at >= 12/16, chance expects "
          f"{38*stats.binom.sf(11, 16, 0.5):.2f}, P(4 or more) = {stats.binom.sf(3, 38, stats.binom.sf(11, 16, 0.5)):.3f}")
    print(f"  its lowest score, 25 % = 4/16: P(4/16 or worse, some listener of 38) = {1-(1-stats.binom.cdf(4, 16, 0.5))**38:.2f}")
    print(f"  Bayes factor 0.718 for the MMN effect = {1/0.718:.2f} to 1 in favour of no effect (3 is the usual floor of 'moderate')")
    # power: trials needed to detect the pooled effect with one listener / one study
    for p1 in (0.527, 0.55, 0.60, 0.65, 0.70):
        z = stats.norm.ppf(0.95) + stats.norm.ppf(0.80)
        n = (z * 0.5 / (p1 - 0.5)) ** 2  # normal approx, one-sided alpha 0.05, power 0.8
        print(f"true p={p1:.3f}: about {math.ceil(n)} trials for 80% power at one-sided alpha 0.05")

    # Waldrep 2020 (AES 149, paper 10417), read in full: not in Reiss (later). Counts per track read from its Fig. 9; the CD labels of
    # tracks 1 and 5 are hidden and share the 312 that the printed total (6181) leaves.
    HD = [154, 180, 150, 171, 158, 141, 123, 195, 163, 170, 154, 165, 199, 158, 158, 183, 167, 179, 221, 175]
    CD = [156, 112, 170, 147, 156, 159, 178, 122, 145, 140, 166, 143, 111, 130, 144, 132, 146, 120, 97, 143]
    N = sum(HD) + sum(CD); r = [h / (h + c) for h, c in zip(HD, CD)]; m = sum(r) / 20
    sd = math.sqrt(sum((x - m) ** 2 for x in r) / 19); se = sd / math.sqrt(20); t = (m - .5) / se
    chi = sum((h - (h + c) * sum(HD) / N) ** 2 / ((h + c) * sum(HD) / N * (1 - sum(HD) / N)) for h, c in zip(HD, CD))
    print(f"\nWaldrep 2020: {sum(HD)}/{N} = {100*sum(HD)/N:.2f} %, exact one-sided binomial p = {stats.binom.sf(sum(HD)-1, N, .5):.1e} (the paper prints P = 0.718847)")
    print(f"  tracks: {100*min(r):.1f} to {100*max(r):.1f} %, {sum(x > .5 for x in r)} of 20 above 50 %; chi2 between tracks {chi:.0f} on 19 df, p = {stats.chi2.sf(chi, 19):.0e}")
    print(f"  tracks as the unit: mean {100*m:.1f} %, SD {100*sd:.1f}, t(19) = {t:.2f}, two-sided p = {2*stats.t.sf(t, 19):.3f}, 95 % [{100*(m-2.093*se):.1f}, {100*(m+2.093*se):.1f}]")
    neff = round(m * (1 - m) / se ** 2); W = {"W": (round(m * neff), neff)}
    print(f"  equivalent independent trials: {neff}")
    show("18 + Waldrep, all trials independent", {**T, "Waldrep2020": (sum(HD), N)})
    show("18 + Waldrep, tracks as unit", {**T, "Waldrep2020": W["W"]})
    show("18 + Waldrep (tracks) + Nittono ABX", {**T, "Waldrep2020": W["W"], "Nittono2020": (320, 608)})
    show("without both, + Waldrep + Nittono", {**noJU, "Waldrep2020": W["W"], "Nittono2020": (320, 608)})
    print("\nMeyer and Moran's reply to Dranove (JAES 58:173-174, 2010), two-sided exact p:")
    for lab, c, n in [("demonstration-quality recent recordings", 109, 240), ("hearing to 15 kHz (reply)", 94, 212), ("hearing to 15 kHz (2007 paper)", 116, 256),
                      ("engineering students, author switching", 44, 104), ("quiet room, mostly alone", 50, 108), ("first six trials (printed 58/16)", 58, 126), ("last six trials", 67, 126)]:
        print(f"  {lab:42s} {c}/{n} = {100*c/n:.1f} %, p = {stats.binomtest(c, n).pvalue:.2f}")
