%chk=nitroaniline
%nprocshared=8
%mem=8GB
#p B3LYP/def2TZVP opt scf=tight

4-Nitroaniline (push-pull), for an electrostatic potential picture in APOST-3Dview

0 1
C  -1.3900   0.0000  0.0
C  -0.6950   1.2038  0.0
C   0.6950   1.2038  0.0
C   1.3900   0.0000  0.0
C   0.6950  -1.2038  0.0
C  -0.6950  -1.2038  0.0
H  -1.2400   2.1477  0.0
H   1.2400   2.1477  0.0
H   1.2400  -2.1477  0.0
H  -1.2400  -2.1477  0.0
N  -2.7700   0.0000  0.0
H  -3.2800   0.8700  0.0
H  -3.2800  -0.8700  0.0
N   2.8500   0.0000  0.0
O   3.4500   1.0700  0.0
O   3.4500  -1.0700  0.0

