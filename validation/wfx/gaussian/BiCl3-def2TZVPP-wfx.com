%nproc=8
%mem=16GB
%chk=BiCl3-def2TZVPP-wfx.chk
# B3LYP/def2TZVPP scf=tight output=wfx

BiCl3-def2TZVPP-wfx: one step, written as .fchk and .wfx (APOST-3Dview reader validation)

0 1
 83      0.000000000     -0.000000000      0.445973352
 17      0.000000000      2.156627157     -0.725799772
 17      1.867693908     -1.078313579     -0.725799772
 17     -1.867693908     -1.078313579     -0.725799772

BiCl3-def2TZVPP-wfx.wfx

