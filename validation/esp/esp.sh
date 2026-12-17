#!/bin/bash -l
#SBATCH -J esp-cubes
#SBATCH -p elephant
#SBATCH -N 1
#SBATCH --ntasks=1
#SBATCH --cpus-per-task=8
#SBATCH --exclude=theopc[56-61,63-65]
#SBATCH -t 04:00:00
#SBATCH --mem 16G
# Gaussian cubegen: the electrostatic potential of the SCF density on an
# 80-point grid per axis, for APOST-3Dview ESP validation.
module load g16_a03
cd $SLURM_SUBMIT_DIR
for j in H2O-ccpVTZ H2O-T-ccpVTZ BiCl3-def2TZVPP NP RNP; do
  cubegen 8 potential=scf $j.fchk $j-esp.cube 80 h && echo "$j done"
  cubegen 8 density=scf $j.fchk $j-density.cube 80 h && echo "$j density done"
done
