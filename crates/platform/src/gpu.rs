//! How busy the graphics card is, and with whom. Windows counts it for each process and each part of the card.
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::System::Performance::*;

pub struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    /// Of the busiest part, 0–1, as in Task Manager.
    pub all: f32,
    pub each: HashMap<u32, f32>,
}
impl Gpu {
    pub fn new() -> Option<Gpu> {
        unsafe {
            let mut g = Gpu { query: Default::default(), counter: Default::default() };
            if PdhOpenQueryW(None, 0, &mut g.query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(g.query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut g.counter) != 0 {
                return None;
            }
            PdhCollectQueryData(g.query);
            Some(g)
        }
    }
    /// Since the last time this was asked.
    pub fn load(&mut self) -> Load {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return Load::default();
            }
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, None);
            if size == 0 {
                return Load::default();
            }
            // Whole items first, then the names they point to.
            let mut b: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![Default::default(); size as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut n, Some(b.as_mut_ptr())) != 0 {
                return Load::default();
            }
            let items = b.iter().take(n as usize).filter(|i| i.FmtValue.CStatus == 0).map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue));
            add(items)
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
/// `pid_4_luid_0x0_0x1_phys_0_eng_3_engtype_3D` → the process, and which part of which card.
fn part(name: &str) -> Option<(u32, &str)> {
    let (pid, part) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, part))
}
fn add(items: impl Iterator<Item = (String, f64)>) -> Load {
    let mut parts: HashMap<String, f64> = HashMap::new();
    let mut each: HashMap<u32, f32> = HashMap::new();
    for (name, v) in items {
        let Some((pid, part)) = part(&name).filter(|_| v > 0.0) else { continue };
        *parts.entry(part.into()).or_default() += v;
        let e = each.entry(pid).or_default();
        *e = e.max((v / 100.0) as f32);
    }
    Load { all: (parts.values().copied().fold(0.0, f64::max) / 100.0).min(1.0) as f32, each }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_busiest_part_counts() {
        let v = [
            ("pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 30.0),
            ("pid_20_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_10_luid_0x0_0x1_phys_0_eng_4_engtype_VideoDecode", 40.0),
            ("odd", 99.0),
        ];
        let l = add(v.into_iter().map(|(n, v)| (n.to_string(), v)));
        assert!((l.all - 0.5).abs() < 1e-6 && (l.each[&10] - 0.4).abs() < 1e-6 && (l.each[&20] - 0.2).abs() < 1e-6);
        assert_eq!(add(std::iter::empty()), Load::default());
    }
}
