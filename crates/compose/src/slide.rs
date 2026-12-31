//! A list on its way to where it is scrolled to. Every step of the wheel changes where that is, perhaps many times
//! while it moves. An animation that is started again begins from rest, and shows its first picture twice: with a step
//! every few milliseconds the list would hardly move, and then jump. So there is one clock that runs on, and only the
//! formula of the way is exchanged, which goes on from the same place at the same speed.
use crate::glass::{put, span};
use smooth_motion::Spring;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::UI::Composition::*;
use windows_numerics::Vector3;

/// The clock is set to nought again before its numbers get too coarse.
const LONG: Duration = Duration::from_secs(600);
/// So many times the inverse of the speed of a spring, and nobody can tell it from having arrived.
const OVER: f32 = 14.0;

/// From one place to another, without swinging past it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    from: f32,
    /// How fast it is at the beginning, per second.
    fast: f32,
    to: f32,
    omega: f32,
    since: Instant,
}
impl Way {
    fn at(&self, t: Instant) -> (f32, f32) {
        let gone = t.saturating_duration_since(self.since).as_secs_f32();
        if gone * self.omega > OVER {
            return (self.to, 0.0);
        }
        Spring::new(self.omega, 1.0).sample(self.from, self.fast, self.to, gone)
    }
    /// Go on to somewhere else.
    fn on(&self, t: Instant, to: f32, omega: f32) -> Way {
        let (from, fast) = self.at(t);
        Way { from, fast, to, omega, since: t }
    }
    fn end(&self) -> Instant {
        self.since + Duration::from_secs_f32(OVER / self.omega)
    }
}

/// When the next picture is shown.
fn picture(now: Instant) -> Instant {
    let mut i = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    let (mut count, mut rate) = (0, 0);
    unsafe {
        if DwmGetCompositionTimingInfo(Default::default(), &mut i).is_err() || QueryPerformanceCounter(&mut count).is_err() || QueryPerformanceFrequency(&mut rate).is_err() {
            return now;
        }
    }
    now + Duration::from_secs_f64(until(count as u64, i.qpcVBlank, i.qpcRefreshPeriod) as f64 / rate.max(1) as f64)
}
/// How long until the next beat, when one of them was or is `at`.
fn until(now: u64, at: u64, period: u64) -> u64 {
    match period {
        0 => 0,
        p if at >= now => (at - now) % p,
        p => (p - (now - at) % p) % p,
    }
}

pub struct Slide {
    what: Visual,
    clock: CompositionPropertySet,
    /// When the clock was at nought. `None`: it stands still, and so does the list.
    began: Option<Instant>,
    way: Way,
}
impl Slide {
    pub fn new(what: &impl Interface) -> Result<Slide> {
        let what: Visual = what.cast()?;
        let clock = what.Compositor()?.CreatePropertySet()?;
        clock.InsertScalar(h!("t"), 0.0)?;
        Ok(Slide { what, clock, began: None, way: Way { from: 0.0, fast: 0.0, to: 0.0, omega: 1.0, since: Instant::now() } })
    }
    /// Be there at once.
    pub fn set(&mut self, y: f32) -> Result<()> {
        self.way = Way { from: y, fast: 0.0, to: y, ..self.way };
        self.rest()
    }
    /// Go there, from wherever it is and as fast as it is.
    pub fn go(&mut self, y: f32, on: Option<Spring>) -> Result<()> {
        let Some(s) = on else { return self.set(y) };
        let now = picture(Instant::now());
        self.way = self.way.on(now, y, s.omega);
        let c = self.what.Compositor()?;
        let began = match self.began.filter(|b| now.saturating_duration_since(*b) < LONG - Duration::from_secs(60)) {
            Some(b) => b,
            None => {
                let a = c.CreateScalarKeyFrameAnimation()?;
                a.InsertKeyFrame(0.0, 0.0)?;
                a.InsertKeyFrameWithEasingFunction(1.0, LONG.as_secs_f32(), &c.CreateLinearEasingFunction()?)?;
                a.SetDuration(span(LONG))?;
                self.clock.StartAnimation(h!("t"), &a)?;
                *self.began.insert(now)
            }
        };
        let w = &self.way;
        // The same formula as `Spring::sample`. The compositor may still be at the picture before.
        let e = c.CreateExpressionAnimationWithExpression(h!("to + (d + v * Max(k.t - s, -0.02)) * Pow(2.7182818, -w * Max(k.t - s, -0.02))"))?;
        e.SetReferenceParameter(h!("k"), &self.clock)?;
        let d = w.from - w.to;
        for (name, v) in [(h!("to"), w.to), (h!("d"), d), (h!("v"), w.fast + w.omega * d), (h!("w"), w.omega), (h!("s"), now.saturating_duration_since(began).as_secs_f32())] {
            e.SetScalarParameter(name, v)?;
        }
        self.what.StartAnimation(h!("Offset.Y"), &e)
    }
    /// It has arrived: nothing has to be worked out any more, and the clock can stop. When this has to be asked again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let end = self.began.map(|_| self.way.end())?;
        if now < end {
            return Some(end);
        }
        let _ = self.rest();
        None
    }
    fn rest(&mut self) -> Result<()> {
        let y = self.way.to;
        self.what.SetOffset(Vector3 { X: 0.0, Y: y, Z: 0.0 })?;
        put(&self.what, h!("Offset.Y"), y)?;
        if self.began.take().is_some() {
            self.clock.StopAnimation(h!("t"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn way(omega: f32) -> (Way, Instant) {
        let t = Instant::now();
        (Way { from: 0.0, fast: 0.0, to: 0.0, omega, since: t }, t)
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_step_on_the_way_changes_neither_place_nor_speed() {
        let (w, t) = way(17.0);
        let a = w.on(t, -92.0, 17.0);
        let (x, v) = a.at(t + ms(60));
        let b = a.on(t + ms(60), -184.0, 40.0);
        assert!(x < -5.0 && v < -100.0);
        assert_eq!(b.at(t + ms(60)), (x, v));
        assert_eq!(b.at(b.end() + ms(1)), (-184.0, 0.0));
    }
    #[test]
    fn many_small_steps_are_one_movement() {
        // As a touchpad sends them: far more often than there are pictures.
        let (mut w, t) = way(40.0);
        let (mut to, mut last, mut fast) = (0.0, 0.0, vec![]);
        for i in 0..60u64 {
            to -= 8.0;
            w = w.on(t + ms(i * 9), to, 40.0);
            let x = w.at(t + ms(i * 9 + 9)).0;
            fast.push(last - x);
            last = x;
        }
        assert!(fast.windows(2).all(|f| f[1] > f[0] - 0.05), "it never gets slower on the way: {fast:?}");
        assert!((fast[40] - 8.0).abs() < 0.2, "it keeps up");
        // Twice the inverse of the speed of the spring: 50 ms, at 8 a step.
        assert!(last - to < 8.0 / 9.0 * 50.0, "and is not far behind: {}", last - to);
    }
    #[test]
    fn turning_the_wheel_on_does_not_stop_the_list() {
        let (mut w, t) = way(17.0);
        let (mut slow, mut quick) = (f32::MAX, 0f32);
        for i in 0..10u64 {
            w = w.on(t + ms(i * 70), -92.0 * (i + 1) as f32, 17.0);
            if i > 4 {
                for q in 0..70 {
                    let v = -w.at(t + ms(i * 70 + q)).1;
                    (slow, quick) = (slow.min(v), quick.max(v));
                }
            }
        }
        assert!(slow > quick * 0.7, "between {slow} and {quick}");
    }
    #[test]
    fn it_arrives() {
        let (w, t) = way(17.0);
        let a = w.on(t, -2000.0, 17.0);
        assert!((a.at(a.end() - ms(5)).0 + 2000.0).abs() < 0.1);
    }
    #[test]
    fn the_next_picture() {
        assert_eq!([until(100, 90, 16), until(100, 100, 16), until(100, 103, 16), until(100, 50, 16), until(100, 135, 16)], [6, 0, 3, 14, 3]);
        assert_eq!(until(100, 90, 0), 0);
    }
}
