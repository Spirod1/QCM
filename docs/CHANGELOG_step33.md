# CHANGELOG — Step33 (Proof bundle / Evidence packaging)

Objectif : rendre **très simple** la production + l’archivage des preuves exigées par le CDC (SLO/charge, restore drill, sécurité) via une commande unique.

## Ajouts
- `scripts/collect_proofs.sh` : collecte + snapshot + manifest sha256 + bundle zip.
- `scripts/collect_proofs.ps1` : équivalent Windows (optionnel).

## Modifications
- `docs/perf_slo.md` : remplacement du placeholder environnement par une méthode reproductible.
- `docs/proofs.md` : recommande la commande unique `collect_proofs` et explique où trouver le bundle.
- `docs/done-criteria.md` : DONE inclut l’archivage du bundle + MANIFEST.
