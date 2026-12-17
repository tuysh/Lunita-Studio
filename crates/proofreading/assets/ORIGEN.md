# Diccionario de español

Los archivos es.aff y es.dic son del proyecto Recopilación de léxicos de uso
español (RLA-ES), coordinado por Santiago Bosio. Consulta README.txt para los
créditos. Lunita utiliza la variante panhispánica de la versión 2.9 bajo la
licencia Mozilla Public License 2.0, de acuerdo con la opción MPL 1.1 o
posterior de la distribución. El texto de la licencia se incluye en los
avisos de terceros junto con el de Spellbook, que también usa MPL 2.0.

- Fuentes y licencia de los datos de RLA-ES en https://github.com/sbosio/rla-es/tree/v2.9
- Paquete de datos en https://github.com/sbosio/rla-es/releases/download/v2.9/es.oxt
- Motor de ortografía en https://crates.io/crates/spellbook/0.4.2

Se conservaron los diccionarios originales sin modificaciones. Al cargarlos,
Lunita reasigna siete identificadores internos de afijos para que quepan en
16 bits sin colisiones. La transformación no afecta al manuscrito.

Para verificar la procedencia con las herramientas de GNU y GitHub CLI, desde
este directorio, en una carpeta de descarga temporal

```sh
tmp=$(mktemp -d)
gh release download v2.9 --repo sbosio/rla-es --pattern es.oxt --dir "$tmp"
(cd "$tmp" && echo 'b08a1a0e3e044697f63a67184f591f7e2c37bbb53bbfbb4780bcbd84929d6e8c  es.oxt' | sha256sum -c -)
for file in es.aff es.dic README.txt; do
    unzip -p "$tmp/es.oxt" "$file" | cmp "$file" -
done
```
