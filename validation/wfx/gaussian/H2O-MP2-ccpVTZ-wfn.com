%nproc=4
%mem=8GB
%chk=H2O-MP2-ccpVTZ-wfn.chk
# MP2/cc-pVTZ density=current scf=tight output=wfn

H2O-MP2-ccpVTZ-wfn: one step, written as .fchk and .wfn (APOST-3Dview reader validation)

0 1
8       -0.772305631      0.000000000     -1.921100136
1       -0.772305631      0.759337000     -1.325057136
1       -0.772305631     -0.759337000     -1.325057136

H2O-MP2-ccpVTZ-wfn.wfn

