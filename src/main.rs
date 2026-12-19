//! Reloj del mago — CLI en español.
//! Muestra, para la ubicación detectada por IP (u obligada con --lat/--lon/--tz):
//! hora planetaria actual y siguiente, regente del día, tabla de las 24 horas,
//! fase lunar, clima actual (Open-Meteo) y precio de Bitcoin (CoinGecko)
//! con las marcas de Pablo ($40,000 / $60,000 / $80,000; piso de venta $60,000).
//! Si una API falla, degrada con elegancia: «sin dato» y sigue.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use serde_json::Value;
use std::time::Duration as StdDuration;

// ---------- Constantes ----------

const LAT_FALLBACK: f64 = 19.4535; // Tlatelolco, CDMX
const LON_FALLBACK: f64 = -99.1411;
const TZ_FALLBACK: &str = "America/Mexico_City";
const MARCAS_BTC: [f64; 3] = [40_000.0, 60_000.0, 80_000.0];
const PISO_VENTA: f64 = 60_000.0;

// ---------- Planetas ----------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Planeta {
    Saturno,
    Jupiter,
    Marte,
    Sol,
    Venus,
    Mercurio,
    Luna,
}

/// Orden caldeo: de movimiento aparente más lento a más rápido.
const CALDEO: [Planeta; 7] = [
    Planeta::Saturno,
    Planeta::Jupiter,
    Planeta::Marte,
    Planeta::Sol,
    Planeta::Venus,
    Planeta::Mercurio,
    Planeta::Luna,
];

impl Planeta {
    fn nombre(&self) -> &'static str {
        match self {
            Planeta::Saturno => "Saturno",
            Planeta::Jupiter => "Júpiter",
            Planeta::Marte => "Marte",
            Planeta::Sol => "Sol",
            Planeta::Venus => "Venus",
            Planeta::Mercurio => "Mercurio",
            Planeta::Luna => "Luna",
        }
    }
    fn simbolo(&self) -> &'static str {
        match self {
            Planeta::Saturno => "♄",
            Planeta::Jupiter => "♃",
            Planeta::Marte => "♂",
            Planeta::Sol => "☉",
            Planeta::Venus => "♀",
            Planeta::Mercurio => "☿",
            Planeta::Luna => "☽",
        }
    }
    fn indice_calde(&self) -> usize {
        CALDEO.iter().position(|p| p == self).unwrap()
    }
}

/// Regente del día según el día de la semana (el día planetario nace al amanecer).
fn regente_del_dia(wd: Weekday) -> Planeta {
    match wd {
        Weekday::Sun => Planeta::Sol,
        Weekday::Mon => Planeta::Luna,
        Weekday::Tue => Planeta::Marte,
        Weekday::Wed => Planeta::Mercurio,
        Weekday::Thu => Planeta::Jupiter,
        Weekday::Fri => Planeta::Venus,
        Weekday::Sat => Planeta::Saturno,
    }
}

// ---------- Ubicación ----------

struct Ubicacion {
    lat: f64,
    lon: f64,
    tz: Tz,
    tz_nombre: String,
    etiqueta: String,
    origen: String,
}

struct Args {
    lat: Option<f64>,
    lon: Option<f64>,
    tz: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { lat: None, lon: None, tz: None };
    let argv: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--lat" => {
                if i + 1 < argv.len() {
                    a.lat = argv[i + 1].parse().ok();
                    i += 1;
                }
            }
            "--lon" => {
                if i + 1 < argv.len() {
                    a.lon = argv[i + 1].parse().ok();
                    i += 1;
                }
            }
            "--tz" => {
                if i + 1 < argv.len() {
                    a.tz = Some(argv[i + 1].clone());
                    i += 1;
                }
            }
            "--help" | "-h" => {
                println!("Reloj del mago\n\nUso: reloj [--lat <grados>] [--lon <grados>] [--tz <Zona_IANA>]\n\nSin argumentos detecta la ubicación por IP (ip-api.com).\nSi la geolocalización falla, cae a Tlatelolco, CDMX.\nEjemplos:\n  reloj --lat 19.4535 --lon -99.1411 --tz America/Mexico_City");
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }
    a
}

/// Geolocalización por IP con ip-api.com (sin llave).
fn geolocalizar(client: &reqwest::blocking::Client) -> Option<(f64, f64, String, String)> {
    let url = "http://ip-api.com/json/?fields=status,city,regionName,country,lat,lon,timezone";
    let v: Value = client.get(url).send().ok()?.json().ok()?;
    if v.get("status")?.as_str()? != "success" {
        return None;
    }
    let lat = v.get("lat")?.as_f64()?;
    let lon = v.get("lon")?.as_f64()?;
    let tz = v.get("timezone")?.as_str()?.to_string();
    let ciudad = v.get("city").and_then(|x| x.as_str()).unwrap_or("");
    let region = v.get("regionName").and_then(|x| x.as_str()).unwrap_or("");
    let pais = v.get("country").and_then(|x| x.as_str()).unwrap_or("");
    let etiqueta = [ciudad, region, pais]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    Some((lat, lon, tz, etiqueta))
}

fn resolver_ubicacion(client: &reqwest::blocking::Client, args: &Args) -> Ubicacion {
    let geo = geolocalizar(client);

    // Overrides --lat/--lon mandan sobre la IP.
    if let (Some(lat), Some(lon)) = (args.lat, args.lon) {
        let tz_nombre = args
            .tz
            .clone()
            .or_else(|| geo.as_ref().map(|g| g.2.clone()))
            .unwrap_or_else(|| TZ_FALLBACK.to_string());
        let tz: Tz = tz_nombre.parse().unwrap_or(chrono_tz::America::Mexico_City);
        return Ubicacion {
            lat,
            lon,
            tz,
            tz_nombre,
            etiqueta: "ubicación indicada por --lat/--lon".to_string(),
            origen: "manual (--lat/--lon)".to_string(),
        };
    }

    if let Some((lat, lon, tz_nombre, etiqueta)) = geo {
        let tz: Tz = match tz_nombre.parse() {
            Ok(t) => t,
            Err(_) => return ubicacion_fallback("la zona detectada por IP no se reconoció"),
        };
        return Ubicacion {
            lat,
            lon,
            tz,
            tz_nombre,
            etiqueta,
            origen: "detectada por IP (ip-api.com)".to_string(),
        };
    }

    ubicacion_fallback("la geolocalización por IP falló")
}

fn ubicacion_fallback(motivo: &str) -> Ubicacion {
    Ubicacion {
        lat: LAT_FALLBACK,
        lon: LON_FALLBACK,
        tz: TZ_FALLBACK.parse().unwrap(),
        tz_nombre: TZ_FALLBACK.to_string(),
        etiqueta: "Tlatelolco, Ciudad de México".to_string(),
        origen: format!("respaldo fijo — {}", motivo),
    }
}

// ---------- Sol: Open-Meteo y cálculo local NOAA ----------

struct SolDelDia {
    salida: DateTime<Tz>,
    puesta: DateTime<Tz>,
}

/// Open-Meteo: sunrise/sunset locales para un rango de fechas + clima actual.
/// Devuelve (mapa fecha→(salida,puesta) en hora local ingenua, clima).
fn open_meteo(
    client: &reqwest::blocking::Client,
    ubi: &Ubicacion,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Option<(Vec<(NaiveDate, NaiveDateTime, NaiveDateTime)>, Option<Value>)> {
    let tz_enc = ubi.tz_nombre.replace('/', "%2F");
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&daily=sunrise,sunset&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&timezone={}&start_date={}&end_date={}",
        ubi.lat,
        ubi.lon,
        tz_enc,
        desde.format("%Y-%m-%d"),
        hasta.format("%Y-%m-%d")
    );
    let v: Value = client.get(&url).send().ok()?.json().ok()?;
    let daily = v.get("daily")?;
    let fechas = daily.get("time")?.as_array()?;
    let salidas = daily.get("sunrise")?.as_array()?;
    let puestas = daily.get("sunset")?.as_array()?;
    let mut out = Vec::new();
    for i in 0..fechas.len() {
        let f: NaiveDate = fechas[i].as_str()?.parse().ok()?;
        let s: NaiveDateTime = salidas[i].as_str()?.parse().ok()?;
        let p: NaiveDateTime = puestas[i].as_str()?.parse().ok()?;
        out.push((f, s, p));
    }
    let clima = v.get("current").cloned();
    Some((out, clima))
}

/// Algoritmo solar NOAA: minutos UTC de salida y puesta para una fecha.
fn sol_noaa(fecha: NaiveDate, lat: f64, lon: f64) -> (f64, f64) {
    let n = fecha.ordinal() as f64;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (n - 1.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * gamma.cos() - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let lat_r = lat.to_radians();
    let zenith = 90.833_f64.to_radians();
    let cos_ha = (zenith.cos() / (lat_r.cos() * decl.cos()) - lat_r.tan() * decl.tan())
        .clamp(-1.0, 1.0);
    let ha_deg = cos_ha.acos().to_degrees();
    let salida = 720.0 - 4.0 * (lon + ha_deg) - eqtime;
    let puesta = 720.0 - 4.0 * (lon - ha_deg) - eqtime;
    (salida, puesta)
}

fn sol_local_noaa(fecha: NaiveDate, ubi: &Ubicacion) -> SolDelDia {
    let (s_min, p_min) = sol_noaa(fecha, ubi.lat, ubi.lon);
    let base = fecha.and_hms_opt(0, 0, 0).unwrap();
    let a_dt = |min: f64| -> DateTime<Tz> {
        let utc = DateTime::<Utc>::from_naive_utc_and_offset(base, Utc)
            + Duration::seconds((min * 60.0) as i64);
        utc.with_timezone(&ubi.tz)
    };
    SolDelDia { salida: a_dt(s_min), puesta: a_dt(p_min) }
}

// ---------- Luna ----------

fn fase_lunar(ahora_utc: DateTime<Utc>) -> (f64, f64, &'static str, &'static str) {
    // Luna nueva conocida: 6 ene 2000, 18:14 UTC. Periodo sinódico medio.
    let epoch = Utc.with_ymd_and_hms(2000, 1, 6, 18, 14, 0).unwrap();
    let periodo = 29.530588853_f64;
    let dias = (ahora_utc - epoch).num_seconds() as f64 / 86_400.0;
    let edad = dias.rem_euclid(periodo);
    let iluminacion = (1.0 - (2.0 * std::f64::consts::PI * edad / periodo).cos()) / 2.0 * 100.0;
    let (nombre, simbolo) = if edad < 1.84566 {
        ("Luna nueva", "🌑")
    } else if edad < 5.53699 {
        ("Creciente", "🌒")
    } else if edad < 9.22831 {
        ("Cuarto creciente", "🌓")
    } else if edad < 12.91963 {
        ("Gibosa creciente", "🌔")
    } else if edad < 16.61096 {
        ("Luna llena", "🌕")
    } else if edad < 20.30228 {
        ("Gibosa menguante", "🌖")
    } else if edad < 23.99361 {
        ("Cuarto menguante", "🌗")
    } else if edad < 27.68493 {
        ("Menguante", "🌘")
    } else {
        ("Luna nueva", "🌑")
    };
    (edad, iluminacion, nombre, simbolo)
}

// ---------- Horas planetarias ----------

#[derive(Clone)]
struct HoraPlanetaria {
    inicio: DateTime<Tz>,
    fin: DateTime<Tz>,
    planeta: Planeta,
    es_dia: bool,
    numero: usize, // 1..=12 dentro de su mitad
}

/// Las 24 horas del día planetario que empieza en `salida` de la fecha dada.
/// `puesta` es la de esa fecha y `salida_siguiente` el amanecer del día siguiente.
fn veinticuatro_horas(
    salida: DateTime<Tz>,
    puesta: DateTime<Tz>,
    salida_siguiente: DateTime<Tz>,
    regente: Planeta,
) -> Vec<HoraPlanetaria> {
    let mut v = Vec::with_capacity(24);
    let base = regente.indice_calde();
    let dur_dia = (puesta - salida) / 12;
    let dur_noche = (salida_siguiente - puesta) / 12;
    for i in 0..12 {
        v.push(HoraPlanetaria {
            inicio: salida + dur_dia * (i as i32),
            fin: salida + dur_dia * ((i + 1) as i32),
            planeta: CALDEO[(base + i) % 7],
            es_dia: true,
            numero: i + 1,
        });
    }
    for i in 0..12 {
        v.push(HoraPlanetaria {
            inicio: puesta + dur_noche * (i as i32),
            fin: puesta + dur_noche * ((i + 1) as i32),
            planeta: CALDEO[(base + 12 + i) % 7],
            es_dia: false,
            numero: i + 1,
        });
    }
    v
}

// ---------- Bitcoin ----------

fn bitcoin(client: &reqwest::blocking::Client) -> Option<(f64, f64)> {
    let url = "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin&vs_currencies=usd&include_24hr_change=true";
    let v: Value = client.get(url).send().ok()?.json().ok()?;
    let b = v.get("bitcoin")?;
    Some((b.get("usd")?.as_f64()?, b.get("usd_24h_change").and_then(|x| x.as_f64()).unwrap_or(0.0)))
}

// ---------- Utilidades de formato ----------

fn fmt_dinero(x: f64) -> String {
    let entero = x.round() as i64;
    let s = entero.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if entero < 0 {
        format!("-${}", out)
    } else {
        format!("${}", out)
    }
}

fn fmt_hora(dt: DateTime<Tz>) -> String {
    dt.format("%H:%M").to_string()
}

const DIAS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
const MESES: [&str; 12] = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
    "octubre", "noviembre", "diciembre",
];

fn fecha_larga(fecha: NaiveDate) -> String {
    let dia = DIAS[(fecha.weekday().num_days_from_monday()) as usize];
    let dia_cap = format!("{}{}", dia.chars().next().unwrap().to_uppercase(), &dia[1..]);
    format!("{} {} de {} de {}", dia_cap, fecha.day(), MESES[(fecha.month() - 1) as usize], fecha.year())
}

fn codigo_clima(code: i64) -> &'static str {
    match code {
        0 => "Despejado",
        1 => "Mayormente despejado",
        2 => "Parcialmente nublado",
        3 => "Nublado",
        45 | 48 => "Niebla",
        51 => "Llovizna ligera",
        53 => "Llovizna",
        55 => "Llovizna intensa",
        56 | 57 => "Llovizna helada",
        61 => "Lluvia ligera",
        63 => "Lluvia",
        65 => "Lluvia intensa",
        66 | 67 => "Lluvia helada",
        71 => "Nieve ligera",
        73 => "Nieve",
        75 => "Nieve intensa",
        77 => "Granos de nieve",
        80 => "Chubascos ligeros",
        81 => "Chubascos",
        82 => "Chubascos violentos",
        85 | 86 => "Chubascos de nieve",
        95 => "Tormenta",
        96 | 99 => "Tormenta con granizo",
        _ => "Sin dato",
    }
}

// ---------- Main ----------

/// Cliente HTTP que respeta los proxies del entorno (HTTPS_PROXY etc.)
/// si existen; en una máquina sin proxy conecta directo.
fn cliente_http() -> reqwest::blocking::Client {
    let mut b = reqwest::blocking::Client::builder()
        .timeout(StdDuration::from_secs(12))
        .user_agent("reloj-del-mago/1.0");
    // Raíces del almacén del sistema, además de las webpki de rustls:
    // necesario tras proxies con inspección TLS y en sistemas con CA propias.
    for cert in rustls_native_certs::load_native_certs().certs {
        if let Ok(c) = reqwest::Certificate::from_der(&cert) {
            b = b.add_root_certificate(c);
        }
    }
    if let Ok(u) = std::env::var("HTTPS_PROXY")
        .or_else(|_| std::env::var("https_proxy"))
        .or_else(|_| std::env::var("ALL_PROXY"))
        .or_else(|_| std::env::var("all_proxy"))
    {
        if let Ok(p) = reqwest::Proxy::https(&u) {
            b = b.proxy(p);
        }
    }
    if let Ok(u) = std::env::var("HTTP_PROXY")
        .or_else(|_| std::env::var("http_proxy"))
        .or_else(|_| std::env::var("ALL_PROXY"))
        .or_else(|_| std::env::var("all_proxy"))
    {
        if let Ok(p) = reqwest::Proxy::http(&u) {
            b = b.proxy(p);
        }
    }
    b.build().expect("no se pudo crear el cliente HTTP")
}

fn main() {
    let args = parse_args();
    let client = cliente_http();

    let ubi = resolver_ubicacion(&client, &args);
    let ahora: DateTime<Tz> = Utc::now().with_timezone(&ubi.tz);
    let hoy = ahora.date_naive();
    let ayer = hoy - Duration::days(1);
    let manana = hoy + Duration::days(1);

    // Sol para ayer/hoy/mañana: Open-Meteo; si falla, cálculo NOAA local.
    let mut fuente_sol = "Open-Meteo";
    let mut clima: Option<Value> = None;
    let mut soles: std::collections::HashMap<NaiveDate, SolDelDia> = std::collections::HashMap::new();
    match open_meteo(&client, &ubi, ayer, manana) {
        Some((lista, cl)) => {
            clima = cl;
            for (f, s, p) in lista {
                if let (Some(salida), Some(puesta)) = (
                    ubi.tz.from_local_datetime(&s).single(),
                    ubi.tz.from_local_datetime(&p).single(),
                ) {
                    soles.insert(f, SolDelDia { salida, puesta });
                }
            }
        }
        None => {
            fuente_sol = "cálculo local (NOAA) — Open-Meteo sin respuesta";
        }
    }
    for f in [ayer, hoy, manana] {
        soles.entry(f).or_insert_with(|| sol_local_noaa(f, &ubi));
    }
    let sol_ayer = &soles[&ayer];
    let sol_hoy = &soles[&hoy];
    let sol_manana = &soles[&manana];

    // Día planetario vigente: si aún no amanece, manda el que empezó ayer.
    let (fecha_planetaria, horas) = if ahora < sol_hoy.salida {
        (
            ayer,
            veinticuatro_horas(sol_ayer.salida, sol_ayer.puesta, sol_hoy.salida, regente_del_dia(ayer.weekday())),
        )
    } else {
        (
            hoy,
            veinticuatro_horas(sol_hoy.salida, sol_hoy.puesta, sol_manana.salida, regente_del_dia(hoy.weekday())),
        )
    };
    let regente = regente_del_dia(fecha_planetaria.weekday());
    let pos_actual = horas.iter().position(|h| ahora >= h.inicio && ahora < h.fin);
    let btc = bitcoin(&client);
    let (edad_lunar, ilum, nombre_fase, simbolo_fase) = fase_lunar(ahora.with_timezone(&Utc));

    // ===== Salida =====
    println!();
    println!("        ☉  RELOJ DEL MAGO  ☽");
    println!("  ───────────────────────────────────────────");
    println!("  Ubicación: {} ({:.4}, {:.4})", ubi.etiqueta, ubi.lat, ubi.lon);
    println!("  Zona: {} · {}", ubi.tz_nombre, ubi.origen);
    println!("  {} · {}", fecha_larga(hoy), fmt_hora(ahora));
    println!();

    println!("  — EL CIELO —");
    println!(
        "  Salida del sol: {} · Puesta del sol: {}  ({})",
        fmt_hora(sol_hoy.salida),
        fmt_hora(sol_hoy.puesta),
        fuente_sol
    );
    println!(
        "  Luna: {} {} · iluminación {:.0}% · edad {:.1} días",
        simbolo_fase, nombre_fase, ilum, edad_lunar
    );
    match &clima {
        Some(c) => {
            let temp = c.get("temperature_2m").and_then(|x| x.as_f64());
            let code = c.get("weather_code").and_then(|x| x.as_i64()).unwrap_or(-1);
            let viento = c.get("wind_speed_10m").and_then(|x| x.as_f64());
            let hum = c.get("relative_humidity_2m").and_then(|x| x.as_f64());
            match temp {
                Some(t) => println!(
                    "  Clima: {} · {:.1} °C · viento {:.0} km/h · humedad {:.0}%",
                    codigo_clima(code),
                    t,
                    viento.unwrap_or(0.0),
                    hum.unwrap_or(0.0)
                ),
                None => println!("  Clima: sin dato"),
            }
        }
        None => println!("  Clima: sin dato"),
    }
    println!();

    println!("  — HORA PLANETARIA —");
    println!(
        "  Regente del día: {} {} (día planetario del {})",
        regente.simbolo(),
        regente.nombre(),
        fecha_larga(fecha_planetaria).to_lowercase()
    );
    if let Some(idx) = pos_actual {
        let h = &horas[idx];
        let restan = (h.fin - ahora).num_minutes();
        println!(
            "  Hora actual: {} {} — hora {} n.º {} de 12 · {}–{} · termina en {} min",
            h.planeta.simbolo(),
            h.planeta.nombre(),
            if h.es_dia { "diurna" } else { "nocturna" },
            h.numero,
            fmt_hora(h.inicio),
            fmt_hora(h.fin),
            restan
        );
        if let Some(sig) = horas.get(idx + 1) {
            println!(
                "  Siguiente: {} {} · empieza {}",
                sig.planeta.simbolo(),
                sig.planeta.nombre(),
                fmt_hora(sig.inicio)
            );
        } else {
            println!("  Siguiente: la primera hora del próximo amanecer");
        }
    } else {
        println!("  Hora actual: sin dato");
    }
    println!();

    println!("  — BITCOIN —");
    match btc {
        Some((precio, cambio)) => {
            println!("  BTC: {} USD ({:+.2}% en 24 h)", fmt_dinero(precio), cambio);
            let cercana = MARCAS_BTC
                .iter()
                .min_by(|a, b| (precio - **a).abs().partial_cmp(&(precio - **b).abs()).unwrap())
                .unwrap();
            let dist = precio - cercana;
            println!(
                "  Marca más cercana: {} ({} por {})",
                fmt_dinero(*cercana),
                fmt_dinero(dist.abs()),
                if dist >= 0.0 { "encima" } else { "debajo" }
            );
            for m in MARCAS_BTC {
                println!(
                    "    {} {}: {}",
                    if precio >= m { "✓" } else { "·" },
                    fmt_dinero(m),
                    if precio >= m { "superada" } else { "por alcanzar" }
                );
            }
            if precio >= PISO_VENTA {
                println!("  Piso de venta {}: YA CRUZADO — zona de venta según tu regla.", fmt_dinero(PISO_VENTA));
            } else {
                println!(
                    "  Piso de venta {}: faltan {} para cruzarlo.",
                    fmt_dinero(PISO_VENTA),
                    fmt_dinero(PISO_VENTA - precio)
                );
            }
        }
        None => println!("  BTC: sin dato"),
    }
    println!();

    println!("  — LAS 24 HORAS —");
    println!("  Día (del amanecer a la puesta):");
    for h in horas.iter().filter(|h| h.es_dia) {
        let marca = if pos_actual == horas.iter().position(|x| std::ptr::eq(x, h)) { " ← ahora" } else { "" };
        println!(
            "   {:>2}. {} {:<9} {}–{}{}",
            h.numero,
            h.planeta.simbolo(),
            h.planeta.nombre(),
            fmt_hora(h.inicio),
            fmt_hora(h.fin),
            marca
        );
    }
    println!("  Noche (de la puesta al amanecer):");
    for h in horas.iter().filter(|h| !h.es_dia) {
        let marca = match pos_actual {
            Some(idx) if &horas[idx] as *const _ == h as *const _ => " ← ahora",
            _ => "",
        };
        println!(
            "   {:>2}. {} {:<9} {}–{}{}",
            h.numero,
            h.planeta.simbolo(),
            h.planeta.nombre(),
            fmt_hora(h.inicio),
            fmt_hora(h.fin),
            marca
        );
    }
    println!();
}
