# Troubleshooting

## Vérifier rapidement que `public/static/app.js` *parse* (sans exécuter l’app)

Depuis la racine du repo :

```bash
node -e "const fs=require('fs');const vm=require('vm');new vm.Script(fs.readFileSync('public/static/app.js','utf8'));console.log('OK');"
```

Si la commande affiche `OK`, le fichier est syntaxiquement valide (pas d’erreur de parsing du type `Unexpected token 'catch'`).

> Note: la commande ne lance pas l’app, elle ne fait qu’une validation de parsing JS via `vm.Script`.
