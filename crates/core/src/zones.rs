//! Cities for the world clock, and the time zone of Windows each is in.

/// The name, other names people type, and what Windows calls its time zone.
pub const CITIES: &[(&str, &str, &str)] = &[
    ("Abu Dhabi", "", "Arabian Standard Time"),
    ("Amsterdam", "", "W. Europe Standard Time"),
    ("Athens", "", "GTB Standard Time"),
    ("Auckland", "new zealand wellington", "New Zealand Standard Time"),
    ("Bangkok", "thailand", "SE Asia Standard Time"),
    ("Beijing", "china shenzhen", "China Standard Time"),
    ("Bengaluru", "bangalore", "India Standard Time"),
    ("Berlin", "germany munich frankfurt", "W. Europe Standard Time"),
    ("Boston", "", "Eastern Standard Time"),
    ("Brussels", "belgium", "Romance Standard Time"),
    ("Buenos Aires", "argentina", "Argentina Standard Time"),
    ("Cairo", "egypt", "Egypt Standard Time"),
    ("Cape Town", "", "South Africa Standard Time"),
    ("Chennai", "madras", "India Standard Time"),
    ("Chicago", "", "Central Standard Time"),
    ("Colombo", "sri lanka", "Sri Lanka Standard Time"),
    ("Copenhagen", "denmark", "Romance Standard Time"),
    ("Dallas", "texas austin houston", "Central Standard Time"),
    ("Delhi", "new delhi india", "India Standard Time"),
    ("Denver", "", "Mountain Standard Time"),
    ("Dhaka", "bangladesh", "Bangladesh Standard Time"),
    ("Doha", "qatar", "Arab Standard Time"),
    ("Dubai", "uae emirates", "Arabian Standard Time"),
    ("Dublin", "ireland", "GMT Standard Time"),
    ("Helsinki", "finland", "FLE Standard Time"),
    ("Hong Kong", "", "China Standard Time"),
    ("Honolulu", "hawaii", "Hawaiian Standard Time"),
    ("Hyderabad", "", "India Standard Time"),
    ("Istanbul", "turkey ankara", "Turkey Standard Time"),
    ("Jakarta", "indonesia", "SE Asia Standard Time"),
    ("Jerusalem", "israel tel aviv", "Israel Standard Time"),
    ("Johannesburg", "south africa", "South Africa Standard Time"),
    ("Karachi", "pakistan lahore", "Pakistan Standard Time"),
    ("Kathmandu", "nepal", "Nepal Standard Time"),
    ("Kolkata", "calcutta", "India Standard Time"),
    ("Kuala Lumpur", "malaysia", "Singapore Standard Time"),
    ("Kyiv", "ukraine kiev", "FLE Standard Time"),
    ("Lagos", "nigeria", "W. Central Africa Standard Time"),
    ("Lisbon", "portugal", "GMT Standard Time"),
    ("London", "uk england britain", "GMT Standard Time"),
    ("Los Angeles", "la california", "Pacific Standard Time"),
    ("Madrid", "spain barcelona", "Romance Standard Time"),
    ("Manila", "philippines", "Singapore Standard Time"),
    ("Melbourne", "", "AUS Eastern Standard Time"),
    ("Mexico City", "mexico", "Central Standard Time (Mexico)"),
    ("Miami", "florida", "Eastern Standard Time"),
    ("Milan", "", "W. Europe Standard Time"),
    ("Moscow", "russia", "Russian Standard Time"),
    ("Mumbai", "bombay", "India Standard Time"),
    ("Nairobi", "kenya", "E. Africa Standard Time"),
    ("New York", "nyc usa", "Eastern Standard Time"),
    ("Oslo", "norway", "W. Europe Standard Time"),
    ("Paris", "france", "Romance Standard Time"),
    ("Perth", "", "W. Australia Standard Time"),
    ("Prague", "", "Central Europe Standard Time"),
    ("Pune", "", "India Standard Time"),
    ("Riyadh", "saudi arabia", "Arab Standard Time"),
    ("Rome", "italy", "W. Europe Standard Time"),
    ("San Francisco", "sf silicon valley", "Pacific Standard Time"),
    ("Santiago", "chile", "Pacific SA Standard Time"),
    ("São Paulo", "sao paulo brazil rio", "E. South America Standard Time"),
    ("Seattle", "redmond", "Pacific Standard Time"),
    ("Seoul", "korea", "Korea Standard Time"),
    ("Shanghai", "", "China Standard Time"),
    ("Singapore", "", "Singapore Standard Time"),
    ("Stockholm", "sweden", "W. Europe Standard Time"),
    ("Sydney", "australia", "AUS Eastern Standard Time"),
    ("Taipei", "taiwan", "Taipei Standard Time"),
    ("Tokyo", "japan osaka", "Tokyo Standard Time"),
    ("Toronto", "canada", "Eastern Standard Time"),
    ("Vancouver", "", "Pacific Standard Time"),
    ("Vienna", "austria", "W. Europe Standard Time"),
    ("Warsaw", "poland", "Central European Standard Time"),
    ("Washington", "dc", "Eastern Standard Time"),
    ("Zurich", "switzerland geneva", "W. Europe Standard Time"),
    ("UTC", "gmt", "UTC"),
];

/// The city somebody means: its whole name, how it begins, or another name for it.
pub fn find(text: &str) -> Option<&'static str> {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    let by = |f: &dyn Fn(&str, &str) -> bool| CITIES.iter().find(|c| f(&c.0.to_lowercase(), c.1)).map(|c| c.0);
    by(&|n, _| n == q).or_else(|| by(&|_, o| o == q || o.split(' ').any(|w| w == q))).or_else(|| by(&|n, o| q.chars().count() > 1 && (n.starts_with(&q) || o.contains(&q))))
}
/// The same, with a slip or two in longer names: `istambul`.
pub fn near(text: &str) -> Option<&'static str> {
    let q = text.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    // A name that only begins like a city is another one.
    let whole = |c: &&(&str, &str, &str)| c.0.to_lowercase() == q || c.1 == q || c.1.split(' ').any(|w| w == q);
    if let Some(c) = CITIES.iter().find(whole) {
        return Some(c.0);
    }
    let slips = match q.chars().count() {
        0..=4 => return None,
        5..=6 => 1,
        _ => 2,
    };
    let far = |c: &(&str, &str, &str)| c.1.split(' ').chain([c.0]).filter(|n| n.chars().count() > 4).map(|n| distance(&q, &n.to_lowercase())).min().unwrap_or(9);
    CITIES.iter().map(|c| (far(c), c.0)).min().filter(|c| c.0 <= slips).map(|c| c.1)
}
/// How many letters have to be changed, added or left out.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = (corner + (x != *y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}
pub fn zone(city: &str) -> Option<&'static str> {
    CITIES.iter().find(|c| c.0 == city).map(|c| c.2)
}
/// How a clock differs from the one here: `Tomorrow, 5 h 30 min ahead`. All in seconds.
pub fn apart(here: i64, there: i64) -> String {
    let days = there.div_euclid(86400) - here.div_euclid(86400);
    let day = match days {
        0 => "Today",
        d if d > 0 => "Tomorrow",
        _ => "Yesterday",
    };
    // The two were looked at in the same second, more or less.
    let min = ((there - here) as f64 / 60.0).round() as i64;
    let (h, m) = (min.abs() / 60, min.abs() % 60);
    let by = match (h, m) {
        (0, 0) => return format!("{day}, same time"),
        (h, 0) => format!("{h} h"),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    };
    format!("{day}, {by} {}", if min > 0 { "ahead" } else { "behind" })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cities_by_any_name() {
        assert_eq!(find(" london "), Some("London"));
        assert_eq!(find("Bangalore"), Some("Bengaluru"));
        assert_eq!(find("new y"), Some("New York"));
        assert_eq!(find("japan"), Some("Tokyo"));
        assert_eq!(find("sao paulo"), Some("São Paulo"));
        assert_eq!((find(""), find("x"), find("atlantis")), (None, None, None));
        assert_eq!(zone("Tokyo"), Some("Tokyo Standard Time"));
        assert_eq!(zone("tokyo"), None);
    }
    #[test]
    fn a_slip_is_forgiven() {
        assert_eq!((near("istambul"), near("Istanbul"), near("singapoor")), (Some("Istanbul"), Some("Istanbul"), Some("Singapore")));
        assert_eq!((near("turkey"), near("new york"), near("japan")), (Some("Istanbul"), Some("New York"), Some("Tokyo")));
        // Other places, and no places at all.
        assert_eq!((near("nashik"), near("screen"), near("rome2"), near("atlantis"), near("")), (None, None, None, None, None));
    }
    #[test]
    fn how_far_apart() {
        let noon = 100 * 86400 + 12 * 3600;
        assert_eq!(apart(noon, noon), "Today, same time");
        assert_eq!(apart(noon, noon - 19800), "Today, 5 h 30 min behind");
        assert_eq!(apart(noon, noon + 13 * 3600), "Tomorrow, 13 h ahead");
        assert_eq!(apart(noon, noon - 13 * 3600 + 1), "Yesterday, 13 h behind");
    }
}
