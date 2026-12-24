//! Aggregate measured byte deltas in memory. Write on minute changes and shutdown.
use crate::core::Meter;
use rusqlite::{params, Connection};
use serde_json::json;
use std::collections::VecDeque;
#[derive(Default)]
struct Minute {
    key: i64,
    bytes: [u64; 2],
    peak: [f64; 2],
    cpu: Option<u32>,
    ram: Option<u32>,
    gpu: Option<u32>,
    vram: Option<u32>,
    ping: Option<u32>,
}
#[derive(Default)]
pub struct Log {
    db: Option<Connection>,
    pending: VecDeque<Minute>,
}
impl Log {
    pub fn open() -> Self {
        let db = std::env::var_os("LOCALAPPDATA").and_then(|path| {
            let dir = std::path::PathBuf::from(path).join("Navaa");
            std::fs::create_dir_all(&dir).ok()?;
            Connection::open(dir.join("history.sqlite3")).ok()
        });
        Self::init(db)
    }
    fn init(db: Option<Connection>) -> Self {
        let db=db.filter(|c|{
            let _=c.busy_timeout(std::time::Duration::from_millis(50));
            c.execute_batch("CREATE TABLE IF NOT EXISTS minutes(t INTEGER PRIMARY KEY,rx INTEGER,tx INTEGER,down REAL,up REAL,cpu INTEGER,ram INTEGER,gpu INTEGER,vram INTEGER,ping INTEGER);
            CREATE TABLE IF NOT EXISTS domestic(t INTEGER PRIMARY KEY,n INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS hours(t INTEGER PRIMARY KEY,rx INTEGER,tx INTEGER);").is_ok()
        });
        Self {
            db,
            ..Self::default()
        }
    }
    pub fn record(&mut self, key: i64, before: [u64; 2], m: &Meter, sys: [Option<u32>; 3]) {
        if self.db.is_none() {
            return;
        }
        if self.pending.back().is_none_or(|v| v.key != key) {
            self.flush();
            if self.pending.len() >= 1440 {
                self.pending.pop_front();
            }
            self.pending.push_back(Minute {
                key,
                ..Minute::default()
            });
        }
        let v = self.pending.back_mut().unwrap();
        for (i, n) in before.iter().enumerate() {
            v.bytes[i] = v.bytes[i].saturating_add(m.session[i].saturating_sub(*n));
            v.peak[i] = v.peak[i].max(m.rates[i]);
        }
        [v.cpu, v.ram, v.ping] = sys;
        [v.gpu, v.vram] = m.gpu;
    }
    pub fn flush(&mut self) {
        let Some(c) = &mut self.db else { return };
        if self.pending.is_empty() {
            return;
        }
        let Ok(tx) = c.transaction() else { return };
        for v in &self.pending {
            if tx.execute("INSERT INTO minutes VALUES(?,?,?,?,?,?,?,?,?,?) ON CONFLICT(t) DO UPDATE SET rx=rx+excluded.rx,tx=tx+excluded.tx,down=max(down,excluded.down),up=max(up,excluded.up),cpu=excluded.cpu,ram=excluded.ram,gpu=excluded.gpu,vram=excluded.vram,ping=excluded.ping",
                params![v.key,v.bytes[0],v.bytes[1],v.peak[0],v.peak[1],v.cpu,v.ram,v.gpu,v.vram,v.ping]).is_err(){return}
            if tx.execute("INSERT INTO hours VALUES(?,?,?) ON CONFLICT(t) DO UPDATE SET rx=rx+excluded.rx,tx=tx+excluded.tx",params![v.key/100,v.bytes[0],v.bytes[1]]).is_err(){return}
        }
        if tx.execute("DELETE FROM minutes WHERE t < CAST(strftime('%Y%m%d%H%M','now','localtime','-30 days') AS INTEGER)",[]).is_err(){return}
        if tx.commit().is_ok() {
            self.pending.clear();
        }
    }
    pub fn clear(&mut self) -> rusqlite::Result<()> {
        let tx = self
            .db
            .as_mut()
            .ok_or(rusqlite::Error::InvalidQuery)?
            .transaction()?;
        tx.execute_batch("DELETE FROM minutes; DELETE FROM hours; DELETE FROM domestic;")?;
        tx.commit()?;
        self.pending.clear();
        Ok(())
    }
    pub fn last_day(&self, key: i64) -> VecDeque<[f64; 6]> {
        // Each point is a local wall-clock minute. Leave downtime unplotted.
        let mut output = VecDeque::from(vec![[f64::NAN; 6]; 1440]);
        let minutes = |t: i64| {
            crate::core::ordinal((t / 10000) as u32) as i64 * 1440 + (t / 100 % 100) * 60 + t % 100
        };
        let end = minutes(key);
        if let Some(db) = &self.db {
            if let Ok(mut stmt)=db.prepare("SELECT t,down,up,cpu,gpu,ram,vram FROM minutes WHERE t<=? ORDER BY t DESC LIMIT 1440"){
 if let Ok(rows)=stmt.query_map([key],|r|{
 let mut values=[f64::NAN;6];for(i,n)in values.iter_mut().enumerate(){*n=r.get::<_,Option<f64>>(i+1)?.unwrap_or(f64::NAN);}
 Ok((r.get::<_,i64>(0)?,values))}){
 for (t,values)in rows.flatten(){let age=end-minutes(t);if (0..1440).contains(&age){output[1439-age as usize]=values;}}
 }
 }
        }
        for v in &self.pending {
            let age = end - minutes(v.key);
            if !(0..1440).contains(&age) {
                continue;
            }
            let row = &mut output[1439 - age as usize];
            for i in 0..2 {
                row[i] = row[i].max(v.peak[i]);
            }
            for (i, k) in [v.cpu, v.gpu, v.ram, v.vram].into_iter().enumerate() {
                row[i + 2] = k.map(f64::from).unwrap_or(f64::NAN);
            }
        }
        output
    }
    pub fn days(&self, a: u32, b: u32) -> crate::calendar::Days {
        let mut days = crate::calendar::Days::new();
        if let Some(db) = &self.db {
            if let Ok(mut q) = db.prepare(
                "SELECT t/100,SUM(rx),SUM(tx) FROM hours WHERE t BETWEEN ? AND ? GROUP BY t/100",
            ) {
                if let Ok(rows) = q.query_map(params![a * 100, b * 100 + 23], |r| {
                    Ok((r.get(0)?, [r.get(1)?, r.get(2)?]))
                }) {
                    days.extend(rows.flatten());
                }
            }
        }
        days
    }
    pub fn recent(&self, solar: bool) -> String {
        let mut out = String::new();
        if let Some(c) = &self.db {
            if let Ok(mut q) = c.prepare("SELECT t,rx,tx FROM hours ORDER BY t DESC LIMIT 24") {
                if let Ok(rows) = q.query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, u64>(1)?,
                        r.get::<_, u64>(2)?,
                    ))
                }) {
                    for (t, d, u) in rows.flatten() {
                        out += &format!(
                            "\r\n{}   {:02}:00     ↓ {}     ↑ {}",
                            crate::calendar::fmt((t / 100) as u32, solar),
                            t % 100,
                            crate::core::volume(d),
                            crate::core::volume(u)
                        );
                    }
                }
            }
        }
        out
    }
    pub fn export(&mut self, m: &Meter) -> rusqlite::Result<String> {
        self.flush();
        if self.db.is_none() || !self.pending.is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut data = json!({"domestic":self.domestic().into_iter().collect::<Vec<_>>(),"schema":1,"date":m.day,"today":m.today,"days":m.recent,"sequence":["downloadBytes","uploadBytes"]});
        if let Some(c) = &self.db {
            for (table, sql) in [
                ("hours", "SELECT * FROM hours ORDER BY t"),
                ("minutes", "SELECT * FROM minutes ORDER BY t"),
            ] {
                let mut query = c.prepare(sql)?;
                let records=query.query_map([],|r|{
                    let mut row=json!({"local":r.get::<_,i64>(0)?,"rx":r.get::<_,i64>(1)?,"tx":r.get::<_,i64>(2)?});
                    if table=="minutes"{
                        row["peakBps"]=json!([r.get::<_,f64>(3)?,r.get::<_,f64>(4)?]);
                        for (i,k) in ["cpuPercent","ramPercent","gpuPercent","vramMiB","pingMs"].iter().enumerate(){
                            row[*k]=json!(r.get::<_,Option<u32>>(5+i)?);
                        }
                    }
                    Ok(row)
                })?.collect::<rusqlite::Result<Vec<_>>>()?;
                data[table] = json!(records);
            }
        }
        Ok(data.to_string())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn charts_preserve_gaps_and_midnight() {
        let mut log = Log::init(Some(Connection::open_in_memory().unwrap()));
        let m = Meter {
            rates: [13., 14.],
            gpu: [Some(27), Some(1700)],
            ..Default::default()
        };
        log.record(209912302359, [0, 0], &m, [Some(41), Some(32), None]);
        log.record(209912310001, [0, 0], &m, [None; 3]);
        let points = log.last_day(209912310001);
        assert_eq!(points.len(), 1440);
        assert_eq!(points[1437], [13., 14., 41., 27., 32., 1700.]);
        assert!(points[1438][0].is_nan());
        assert_eq!(points[1439][1], 14.);
        assert!(log.last_day(210001010001).iter().all(|p| p[0].is_nan()));
    }
    #[test]
    fn clear_removes_buffered_and_persisted_history() {
        let mut log = Log::init(Some(Connection::open_in_memory().unwrap()));
        let m = Meter::default();
        log.record(209912312357, [0, 0], &m, [None; 3]);
        log.record(209912312358, [0, 0], &m, [None; 3]);
        log.clear().unwrap();
        let j: serde_json::Value = serde_json::from_str(&log.export(&m).unwrap()).unwrap();
        assert_eq!(j["minutes"], json!([]));
        assert_eq!(j["hours"], json!([]));
    }
    #[test]
    fn writes_are_additive_and_exports_do_not_double_count() {
        let mut log = Log::init(Some(Connection::open_in_memory().unwrap()));
        let mut m = Meter {
            session: [34, 12],
            ..Meter::default()
        };
        log.record(209912312359, [0, 0], &m, [None; 3]);
        log.flush();
        m.session = [39, 13];
        log.record(209912312359, [34, 12], &m, [None; 3]);
        for _ in 0..2 {
            let j: serde_json::Value = serde_json::from_str(&log.export(&m).unwrap()).unwrap();
            assert_eq!(j["minutes"][0]["rx"], 39);
            assert_eq!(j["hours"][0]["tx"], 13);
            assert_eq!(log.days(20991231, 20991231)[&20991231], [39, 13]);
            assert!(log.days(20991230, 20991230).is_empty());
        }
    }
}

impl Log {
    pub fn add_domestic(&self, t: u32, n: u64) -> bool {
        self.db.as_ref().is_some_and(|db| {
            db.execute(
                "INSERT INTO domestic(t,n) VALUES(?,?) ON CONFLICT(t) DO UPDATE SET n=n+excluded.n",
                params![t, n],
            )
            .is_ok()
        })
    }
    pub fn domestic(&self) -> std::collections::BTreeMap<u32, u64> {
        let mut out = std::collections::BTreeMap::new();
        if let Some(db) = &self.db {
            if let Ok(mut q) = db.prepare("SELECT t,n FROM domestic") {
                if let Ok(rows) =
                    q.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u64>(1)?)))
                {
                    out.extend(rows.flatten())
                }
            }
        }
        out
    }
    pub fn hourly(&self) -> Vec<(u32, u64)> {
        let mut map = std::collections::BTreeMap::<u32, u64>::new();
        if let Some(c) = &self.db {
            if let Ok(mut q) = c.prepare("SELECT t,rx+tx FROM hours ORDER BY t") {
                if let Ok(rows) =
                    q.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u64>(1)?)))
                {
                    map.extend(rows.flatten())
                }
            }
        }
        for m in &self.pending {
            let n = map.entry((m.key / 100) as u32).or_default();
            *n = n.saturating_add(m.bytes[0]).saturating_add(m.bytes[1]);
        }
        map.into_iter().collect()
    }
    pub fn import(
        &mut self,
        v: &serde_json::Value,
        today: u32,
    ) -> Result<crate::calendar::Days, ()> {
        use crate::calendar::{key, Days};
        if v["schema"] != 1 {
            return Err(());
        }
        let mut days = Days::new();
        let date = |x: &serde_json::Value| -> Result<u32, ()> {
            let d = x.as_u64().ok_or(())?.try_into().map_err(|_| ())?;
            key(d, false).filter(|k| *k <= today).ok_or(())
        };
        let bytes = |x: &serde_json::Value| x.as_u64().filter(|n| *n < 1u64 << 60).ok_or(());
        for row in v["days"].as_array().ok_or(())? {
            days.insert(date(&row[0])?, [bytes(&row[1][0])?, bytes(&row[1][1])?]);
        }
        days.insert(
            date(&v["date"])?,
            [bytes(&v["today"][0])?, bytes(&v["today"][1])?],
        );
        self.flush();
        if !self.pending.is_empty() {
            return Err(());
        }
        let tx = self.db.as_mut().ok_or(())?.transaction().map_err(|_| ())?;
        tx.execute_batch("DELETE FROM hours;DELETE FROM minutes;DELETE FROM domestic;")
            .map_err(|_| ())?;
        for name in ["hours", "minutes"] {
            for row in v[name].as_array().ok_or(())? {
                let k = row["local"].as_i64().ok_or(())?;
                let h = if name == "hours" {
                    k
                } else {
                    if k % 100 >= 60 {
                        return Err(());
                    }
                    k / 100
                };
                if h % 100 >= 24 {
                    return Err(());
                }
                date(&json!(h / 100))?;
                let rx = bytes(&row["rx"])?;
                let ut = bytes(&row["tx"])?;
                if name == "hours" {
                    tx.execute("INSERT INTO hours VALUES(?,?,?)", params![k, rx, ut])
                        .map_err(|_| ())?;
                } else {
                    let mut sys = [None; 5];
                    for (i, label) in [
                        "cpuPercent",
                        "ramPercent",
                        "gpuPercent",
                        "vramMiB",
                        "pingMs",
                    ]
                    .iter()
                    .enumerate()
                    {
                        sys[i] = row[*label].as_u64().and_then(|x| u32::try_from(x).ok())
                    }
                    let peaks = [
                        row["peakBps"][0].as_f64().ok_or(())?,
                        row["peakBps"][1].as_f64().ok_or(())?,
                    ];
                    tx.execute(
                        "INSERT INTO minutes VALUES(?,?,?,?,?,?,?,?,?,?)",
                        params![
                            k, rx, ut, peaks[0], peaks[1], sys[0], sys[1], sys[2], sys[3], sys[4]
                        ],
                    )
                    .map_err(|_| ())?;
                }
            }
        }
        if let Some(items) = v.get("domestic") {
            for row in items.as_array().ok_or(())? {
                let k = row[0].as_u64().ok_or(())?;
                date(&json!(k / 100))?;
                if k % 100 >= 24 {
                    return Err(());
                }
                tx.execute(
                    "INSERT INTO domestic VALUES(?,?)",
                    params![k, bytes(&row[1])?],
                )
                .map_err(|_| ())?;
            }
        }
        tx.commit().map_err(|_| ())?;
        Ok(days)
    }
}
#[cfg(test)]
mod backup_test {
    use super::*;
    #[test]
    fn rollback() {
        let mut log = Log::init(Some(Connection::open_in_memory().unwrap()));
        let m = Meter {
            day: 20990501,
            session: [14, 5],
            today: [14, 5],
            ..Default::default()
        };
        log.record(209905011109, [0, 0], &m, [None; 3]);
        let mut v: serde_json::Value = serde_json::from_str(&log.export(&m).unwrap()).unwrap();
        log.clear().unwrap();
        assert_eq!(log.import(&v, m.day).unwrap()[&m.day], [14, 5]);
        assert_eq!(log.hourly(), [(2099050111, 19)]);
        v["minutes"][0]["local"] = json!(209905011199i64);
        assert!(log.import(&v, m.day).is_err());
        assert_eq!(log.hourly(), [(2099050111, 19)]);
    }
}
#[test]
fn restore_charges() {
    let mut l = Log::init(Some(Connection::open_in_memory().unwrap()));
    let m = Meter {
        day: 20261222,
        ..Default::default()
    };
    assert!(l.add_domestic(2026122221, 400));
    let v = serde_json::from_str(&l.export(&m).unwrap()).unwrap();
    l.clear().unwrap();
    assert!(l.domestic().is_empty());
    l.import(&v, 20261222).unwrap();
    assert_eq!(l.domestic()[&2026122221], 400);
}
