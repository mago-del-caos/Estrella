# ⭐ Reloj del mago

CLI de terminal en Rust que, al correrlo, muestra el cielo y la hora en clave
planetaria para el lugar donde estés:

- **Ubicación automática por IP** (ip-api.com, sin llave): detecta latitud,
  longitud y zona horaria del dispositivo, y hace todos los cálculos con esa
  ubicación y esa zona. Si la geolocalización falla, cae a Tlatelolco, CDMX
  (19.4535, -99.1411, America/Mexico_City) y lo anota en la salida.
- **Hora planetaria actual y siguiente**, con regente del día: cálculo local
  con el orden caldeo (♄ ♃ ♂ ☉ ♀ ☿ ☽), 12 horas diurnas (amanecer→puesta)
  y 12 nocturnas (puesta→amanecer). Incluye la tabla completa de las 24 horas.
- **Sol**: salida y puesta según Open-Meteo; si la API no responde, se calculan
  localmente con el algoritmo solar NOAA y la salida lo indica.
- **Luna**: fase e iluminación, calculadas localmente con la edad sinódica.
- **Clima actual** en tu ubicación (Open-Meteo).
- **Bitcoin** (CoinGecko): precio en USD, cambio 24 h y las marcas
  $40,000 / $60,000 / $80,000, con el piso de venta de $60,000 señalado.

Si una API falla, el programa degrada con elegancia: muestra lo demás y anota
«sin dato» en la línea afectada. Nunca truena.

## Uso

```sh
cargo run --release
# o el binario ya compilado:
./target/release/reloj
```

Overrides manuales (mandan sobre la detección por IP):

```sh
reloj --lat 19.4535 --lon -99.1411 --tz America/Mexico_City
reloj --help
```

## APIs públicas que usa (sin llaves)

| Dato | Fuente |
|---|---|
| Ubicación por IP | ip-api.com |
| Sol y clima | api.open-meteo.com |
| Bitcoin | api.coingecko.com |

La fase lunar y las horas planetarias se calculan localmente.

## Notas técnicas

- Respeta los proxies del entorno (`HTTPS_PROXY`/`HTTP_PROXY`) si existen y
  carga los certificados raíz del sistema además de los de rustls, para
  funcionar también tras proxies con inspección TLS.
- Crates: `reqwest` (blocking + rustls), `serde_json`, `chrono`, `chrono-tz`,
  `rustls-native-certs`.
