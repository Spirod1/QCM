# CHANGELOG — Step26c (Autosave GC metrics)

## Résumé

Ajout d’une observabilité minimale du **group-commit autosave** (queue + batching) :

- compteurs : enqueued / rejected_full / batches
- histogrammes : batch_size / batch_tx_ms
- gauge : queue_depth (approx.)

Nettoyage des labels “submit” copiés/collés dans la voie autosave (idempotency route label → `autosave`).

## Fichiers modifiés

- `src/metrics.rs`
- `src/state.rs`
- `src/exam.rs`
- `src/autosave_queue.rs`
- `docs/perf-autosave-group-commit.md`
- `docs/perf-2000-raspberry.md`
- `docs/CHANGELOG_step26c.md`
