# Checklist sécurité — Protocole EXAM (pack/unlock/heartbeat/autosave/seal)

## Non divulgation des bonnes réponses (invariant)
- [ ] Aucune bonne réponse dans le HTML/JS/Cache/ServiceWorker.
- [ ] Le scoring est 100% serveur ; aucune logique de correction côté client.
- [ ] Les réponses correctes ne sont jamais renvoyées dans les réponses API en EXAM.

## Pack chiffré / préchargement
- [ ] Pack chiffré téléchargé (taille <= budget) ; déchiffrement limité à Fenêtre N.
- [ ] Inspection : CacheStorage/IndexedDB ne contient pas de clair hors fenêtre N.
- [ ] Tentative d’extraction via DevTools : vérifier purge et non persistance.

## Unlock progressif
- [ ] Rejouage `unlock_window` avec `X-Request-Id` identique ⇒ idempotent.
- [ ] Rejouage `unlock_window` avec `seq` désynchronisé ⇒ rejet (409).
- [ ] Tamper payload : HMAC invalide ⇒ rejet (403/409).
- [ ] Back navigation : <= `max_progress` sans élargir le clair au-delà Fenêtre N.

## Heartbeat / liveness
- [ ] Coupure réseau > seuil continu ⇒ LOCKDOWN (423) + purge + écran bloquant.
- [ ] Flapping : budget cumulé dépassé ⇒ LOCKDOWN.
- [ ] Reprise : nécessite validation serveur (resume/ready).

## Autosave (durabilité / no loss)
- [ ] `X-Request-Id` stable ⇒ pas de doublons (idempotency).
- [ ] ACK autosave => durable (CDC) ; crash client/reload ne perd pas les réponses.
- [ ] Test collision : envoi concurrent depuis 2 onglets ⇒ writer_token invalide l’ancien.

## Seal signé
- [ ] Scellage : signature serveur vérifiable (clé publique), non rejouable.
- [ ] Après seal : aucune mutation possible (423).
- [ ] Test fin simultanée : 1000 seals, sans perte.

## Observabilité
- [ ] Logs corrélables par `request_id` (tous endpoints mutateurs).
- [ ] Audit append-only pour événements critiques (unlock/autosave/seal/lockdown).
