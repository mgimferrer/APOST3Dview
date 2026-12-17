%nproc=4
%mem=8GB
%chk=H2O-T-ccpVTZ-wfn.chk
# uB3LYP/cc-pVTZ guess=mix scf=tight output=wfn

H2O-T-ccpVTZ-wfn: one step, written as .fchk and .wfn (APOST-3Dview reader validation)

0 3
8       -0.772305631      0.000000000     -1.921100136
1       -0.772305631      0.759337000     -1.325057136
1       -0.772305631     -0.759337000     -1.325057136

H2O-T-ccpVTZ-wfn.wfn

