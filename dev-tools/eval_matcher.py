#!/usr/bin/env python3
"""Evaluate matcher0081 on captured touches.
Genuine: enroll with the first N touches of finger A, probe with the remaining A touches.
Impostor: probe the same template with every finger-B touch (and B enrolled vs A probes).
usage: eval_matcher.py captures/fingerA captures/fingerB [N]"""
import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import matcher0081 as M  # noqa: E402
from match_test_prep import read_pgm  # noqa: E402


def load(d):
    return [M.features(read_pgm(p)[2]) for p in sorted(glob.glob(d + '/touch*.pgm'))]


A, B = load(sys.argv[1]), load(sys.argv[2])
n = int(sys.argv[3]) if len(sys.argv) > 3 else 8
print('touches: A=%d B=%d, keypoints A: %s' % (len(A), len(B), [len(f[0]) for f in A]))
gen, imp = [], []
for rot in range(len(A)):  # rotate which touches are enrolled, to use the data fully
    Ar = A[rot:] + A[:rot]
    tpl, probes = Ar[:n], Ar[n:]
    gen += [M.score_template(tpl, p) for p in probes]
    imp += [M.score_template(tpl, p) for p in B]
if len(B) >= n:
    tplB = B[:n]
    imp += [M.score_template(tplB, p) for p in A]
gen.sort()
imp.sort()
print('genuine  scores:', gen)
print('impostor scores:', imp)
top_imp = max(imp) if imp else 0
for t in sorted(set([top_imp + 1, top_imp + 3, top_imp + 5, 12, 15, 20])):
    frr = sum(g < t for g in gen) / max(1, len(gen))
    far = sum(i >= t for i in imp) / max(1, len(imp))
    print('threshold %3d: false reject %5.1f%%   false accept %5.1f%%' % (t, 100 * frr, 100 * far))
