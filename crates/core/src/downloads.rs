//! What is being downloaded, told from the files that browsers and Steam keep about it.
use crate::feeds::vdf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub have: u64,
    /// Browsers do not write down how much there will be.
    pub total: Option<u64>,
    /// Bytes in a second.
    pub speed: f64,
    /// The unfinished file, or the game's number.
    pub key: String,
}
impl Item {
    pub fn share(&self) -> Option<f32> {
        self.total.filter(|t| *t > 0).map(|t| (self.have as f64 / t as f64).clamp(0.0, 1.0) as f32)
    }
    /// Seconds that are left, if it goes on like this.
    pub fn left(&self) -> Option<i64> {
        let rest = self.total?.saturating_sub(self.have);
        (self.speed > 1000.0).then_some((rest as f64 / self.speed) as i64)
    }
}

/// What an unfinished file is going to be called; nothing for any other file.
pub fn unfinished(file: &str) -> Option<String> {
    let (stem, end) = file.rsplit_once('.')?;
    if !["crdownload", "part", "partial", "opdownload"].contains(&end.to_lowercase().as_str()) {
        return None;
    }
    // Chrome does not know the name yet while it asks; Firefox puts some letters before the ending.
    if stem.starts_with("Unconfirmed ") || !stem.contains('.') {
        return Some("Download".into());
    }
    let parts: Vec<&str> = stem.split('.').collect();
    let noise = |s: &str| s.len() == 8 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if end.eq_ignore_ascii_case("part") && parts.len() > 2 && noise(parts[parts.len() - 2]) {
        let mut p = parts.clone();
        p.remove(parts.len() - 2);
        return Some(p.join("."));
    }
    Some(stem.into())
}

/// A game that Steam is downloading, from its manifest.
pub fn steam(acf: &str) -> Option<Item> {
    let number = |k: &str| vdf(acf, k).first().and_then(|v| v.parse::<u64>().ok());
    let (flags, total, have) = (number("StateFlags")?, number("BytesToDownload")?, number("BytesDownloaded")?);
    const PAUSED: u64 = 512;
    const WORKS: u64 = 256 | 1024 | 0x10_0000;
    (flags & WORKS != 0 && flags & PAUSED == 0 && have < total).then_some(())?;
    Some(Item { name: vdf(acf, "name").first()?.to_string(), have, total: Some(total), speed: 0.0, key: format!("steam:{}", vdf(acf, "appid").first()?) })
}

/// Carry the speed over from the last look, `secs` ago, without jumping about.
pub fn speeds(old: &[Item], new: &mut [Item], secs: f64) {
    for n in new {
        if let Some(o) = old.iter().find(|o| o.key == n.key).filter(|_| secs > 0.05) {
            let now = n.have.saturating_sub(o.have) as f64 / secs;
            n.speed = if o.speed == 0.0 { now } else { o.speed * 0.7 + now * 0.3 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let n = |f: &str| unfinished(f);
        assert_eq!(n("film.mkv.crdownload").as_deref(), Some("film.mkv"));
        assert_eq!(n("Unconfirmed 1234.crdownload").as_deref(), Some("Download"));
        assert_eq!(n("setup.Ab3dE_9z.exe.part").as_deref(), Some("setup.exe"));
        assert_eq!(n("setup.exe.part").as_deref(), Some("setup.exe"));
        assert_eq!((n("film.mkv"), n("part")), (None, None));
    }
    #[test]
    fn a_game() {
        let acf = |flags: u32, have: u32| {
            format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"A Game\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"1000\"\n\t\"BytesDownloaded\"\t\t\"{have}\"\n}}")
        };
        let g = steam(&acf(1026, 250)).unwrap();
        assert_eq!((g.name.as_str(), g.share(), g.key.as_str()), ("A Game", Some(0.25), "steam:10"));
        assert_eq!((steam(&acf(4, 1000)), steam(&acf(1026 | 512, 250)), steam(&acf(1026, 1000))), (None, None, None));
    }
    #[test]
    fn how_fast() {
        let a = Item { key: "a".into(), have: 1000, total: Some(100_000), ..Default::default() };
        let mut b = [Item { have: 11_000, ..a.clone() }];
        speeds(std::slice::from_ref(&a), &mut b, 2.0);
        assert_eq!((b[0].speed, b[0].left()), (5000.0, Some(17)));
        let mut c = [Item { have: 11_000, speed: 0.0, ..a }];
        speeds(&b, &mut c, 1.0);
        assert_eq!(c[0].speed, 3500.0);
    }
}
