%nproc=4
%mem=8GB
%chk=H2O-ccpVTZ-wfx.chk
# B3LYP/cc-pVTZ scf=tight output=wfx

H2O-ccpVTZ-wfx: one step, written as .fchk and .wfx (APOST-3Dview reader validation)

0 1
8       -0.772305631      0.000000000     -1.921100136
1       -0.772305631      0.759337000     -1.325057136
1       -0.772305631     -0.759337000     -1.325057136

H2O-ccpVTZ-wfx.wfx

