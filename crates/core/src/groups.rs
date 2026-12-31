//! Apps that share one place on the bar.

use crate::tasks::Task;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: u32,
    pub name: String,
    /// App ids, in the order they are shown.
    pub apps: Vec<String>,
}

const KEY: &str = "group:";

impl Group {
    /// What it goes by where otherwise the id of an app stands.
    pub fn key(&self) -> String {
        format!("{KEY}{}", self.id)
    }
}

pub fn find<'a>(groups: &'a [Group], key: &str) -> Option<&'a Group> {
    let id: u32 = key.strip_prefix(KEY)?.parse().ok()?;
    groups.iter().find(|g| g.id == id)
}
pub fn of<'a>(groups: &'a [Group], app: &str) -> Option<&'a Group> {
    groups.iter().find(|g| g.apps.iter().any(|a| a == app))
}
/// The apps behind a key: those of a group, or the one app itself.
pub fn members(groups: &[Group], key: &str) -> Vec<String> {
    find(groups, key).map_or_else(|| vec![key.to_string()], |g| g.apps.clone())
}

/// Every app is in one group at most, and one app alone is none.
pub fn tidy(groups: &mut Vec<Group>) {
    let mut seen = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    for g in groups.iter_mut() {
        g.apps.retain(|a| !a.is_empty() && !a.starts_with(KEY) && seen.insert(a.clone()));
    }
    groups.retain(|g| g.apps.len() > 1 && ids.insert(g.id));
}

/// Put one thing onto another, each an app or a group. What was there first stays first and keeps its name.
pub fn join(groups: &mut Vec<Group>, onto: &str, what: &str) {
    if onto == what {
        return;
    }
    let mut add = members(groups, what);
    let name = find(groups, what).map(|g| g.name.clone()).unwrap_or_default();
    for g in groups.iter_mut() {
        g.apps.retain(|a| !add.contains(a));
    }
    let id = find(groups, onto).or_else(|| of(groups, onto)).map(|g| g.id);
    match id.and_then(|id| groups.iter_mut().find(|g| g.id == id)) {
        Some(g) => {
            g.apps.append(&mut add);
            if g.name.is_empty() {
                g.name = name;
            }
        }
        None => {
            let id = groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
            add.insert(0, onto.to_string());
            groups.push(Group { id, name, apps: add });
        }
    }
    tidy(groups);
}
pub fn leave(groups: &mut Vec<Group>, app: &str) {
    for g in groups.iter_mut() {
        g.apps.retain(|a| a != app);
    }
    tidy(groups);
}

/// The buttons of the bar: a group stands where the first of its apps would.
pub fn fold(tasks: Vec<Task>, groups: &[Group]) -> Vec<Task> {
    if groups.is_empty() {
        return tasks;
    }
    let mut out: Vec<Task> = vec![];
    for t in &tasks {
        let group = of(groups, &t.id).filter(|g| tasks.iter().filter(|x| g.apps.contains(&x.id)).count() > 1);
        let Some(g) = group else {
            out.push(t.clone());
            continue;
        };
        let id = g.key();
        if !out.iter().any(|o| o.id == id) {
            let windows = tasks.iter().filter(|x| g.apps.contains(&x.id)).flat_map(|x| x.windows.iter().copied()).collect();
            out.push(Task { id, windows, pinned: true });
        }
    }
    out
}

/// Take some apps out of the arrangement and put them next to where the first of `target` is.
pub fn shift(order: &mut Vec<String>, moving: &[String], target: &[String], after: bool) {
    if !order.iter().any(|o| target.contains(o) && !moving.contains(o)) {
        return;
    }
    let held: Vec<String> = order.iter().filter(|o| moving.contains(o)).cloned().collect();
    order.retain(|o| !moving.contains(o));
    let at = order.iter().position(|o| target.contains(o)).unwrap_or(order.len());
    let at = (at + after as usize).min(order.len());
    order.splice(at..at, held);
}

/// Which other thing the pointer is on while something is dragged past them. `reach`: how far from its middle that counts.
pub fn under(centres: &[f32], from: usize, x: f32, reach: f32) -> Option<usize> {
    centres.iter().enumerate().filter(|(i, c)| *i != from && (x - **c).abs() < reach).min_by(|a, b| (x - a.1).abs().total_cmp(&(x - b.1).abs())).map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn shape(groups: &[Group]) -> Vec<String> {
        groups.iter().map(|g| format!("{}={}", g.id, g.apps.join(""))).collect()
    }

    #[test]
    fn joining_and_leaving() {
        let mut g = vec![];
        join(&mut g, "a", "a");
        assert!(g.is_empty());
        join(&mut g, "a", "b");
        join(&mut g, "group:1", "c");
        assert_eq!(shape(&g), ["1=abc"]);
        join(&mut g, "d", "e");
        assert_eq!(shape(&g), ["1=abc", "2=de"]);
        // An app goes from one group to the other, and a group onto an app or another group.
        join(&mut g, "group:2", "c");
        assert_eq!(shape(&g), ["1=ab", "2=dec"]);
        g[1].name = "Work".into();
        join(&mut g, "group:1", "group:2");
        assert_eq!((shape(&g), g[0].name.as_str()), (vec!["1=abdec".into()], "Work"));
        join(&mut g, "x", "group:1");
        assert_eq!((shape(&g), g[0].name.as_str()), (vec!["2=xabdec".into()], "Work"));
        for a in ["a", "b", "d", "e"] {
            leave(&mut g, a);
        }
        assert_eq!(shape(&g), ["2=xc"]);
        leave(&mut g, "c");
        assert!(g.is_empty());
    }

    #[test]
    fn a_group_stands_where_its_first_app_is() {
        let t = |id: &str, w: &[isize]| Task { id: id.into(), windows: w.to_vec(), pinned: false };
        let groups = vec![Group { id: 4, name: String::new(), apps: ids(&["d", "b"]) }, Group { id: 5, name: String::new(), apps: ids(&["a", "gone"]) }];
        let v = fold(vec![t("a", &[1]), t("b", &[2]), t("c", &[]), t("d", &[3, 4])], &groups);
        // One that is alone here is shown as itself.
        assert_eq!(v.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "group:4", "c"]);
        assert_eq!(v[1].windows, [2, 3, 4]);
        assert_eq!(find(&groups, "group:4").unwrap().apps, ids(&["d", "b"]));
        assert!(find(&groups, "group:9").is_none() && find(&groups, "b").is_none());
    }

    #[test]
    fn moving_takes_a_whole_group_along() {
        let mut o = ids(&["a", "b", "c", "d", "e"]);
        shift(&mut o, &ids(&["a", "c"]), &ids(&["d"]), true);
        assert_eq!(o.concat(), "bdace");
        shift(&mut o, &ids(&["e"]), &ids(&["b"]), false);
        assert_eq!(o.concat(), "ebdac");
        shift(&mut o, &ids(&["e"]), &ids(&["nowhere"]), false);
        shift(&mut o, &ids(&["e"]), &ids(&["e"]), true);
        assert_eq!(o.concat(), "ebdac");
    }

    #[test]
    fn only_the_middle_of_an_icon_counts() {
        let c = [20.0, 60.0, 100.0];
        assert_eq!(under(&c, 0, 60.0, 12.0), Some(1));
        assert_eq!(under(&c, 0, 49.0, 12.0), Some(1));
        assert_eq!(under(&c, 0, 40.0, 12.0), None);
        assert_eq!(under(&c, 1, 61.0, 12.0), None);
    }
}
