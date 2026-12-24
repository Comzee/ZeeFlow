# SPDX-License-Identifier: MIT
"""Runs every script of this folder in one go and writes the .out files. bit_regression_robust (nine minutes) and low_band_fit: run them by name."""
import runpy,sys,contextlib,os,traceback
d=os.path.dirname(os.path.abspath(__file__))
for s in (sys.argv[1:] or ('fft_practice','adc_limits','null_depth','ladder_carry','listening_stats','listening_sequential','abx_sdt_check','bit_regression','make_signals')):
    with open(os.path.join(d,s+'.out'),'w') as f, contextlib.redirect_stdout(f):
        sys.argv=[s]+(['/var/tmp/signals','short'] if s=='make_signals' else [])
        try: runpy.run_path(os.path.join(d,s+'.py'),run_name='__main__')
        except Exception: traceback.print_exc(file=f)
