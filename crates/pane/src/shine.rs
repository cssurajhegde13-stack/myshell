//! What makes a folder window look like a piece of glass and not only like a hole: the light that runs together at its
//! edge, and the shine of a lamp above. The compositor of Windows adds it, so nothing is painted again when it moves.
//! The edge lies above everything in the window. The tint of the tabs and the toolbar lies below those, but above what the
//! older parts of the window paint, letters included, so it ends where the folder begins.
use crate::say;
use smooth_compose::effect::Effect;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

struct Piece {
    /// Below and above the contents. They take everything along when they go.
    _targets: [DesktopWindowTarget; 2],
    /// `size` of the window, `r` of its corners, and how `high` the part above the folder is.
    shape: CompositionPropertySet,
    tint: CompositionColorBrush,
    dpi: u32,
    liquid: bool,
}
thread_local! {
    static COMPOSITOR: RefCell<Option<Compositor>> = const { RefCell::new(None) };
    static PIECES: RefCell<HashMap<isize, Piece>> = RefCell::new(HashMap::new());
}

/// A compositor needs one on its thread.
pub fn queue() -> Result<()> {
    if windows::System::DispatcherQueue::GetForCurrentThread().is_err() {
        let o = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        // It has to live as long as the thread.
        std::mem::forget(unsafe { CreateDispatcherQueueController(o) }?);
    }
    Ok(())
}
fn compositor() -> Result<Compositor> {
    COMPOSITOR.with(|c| {
        if let Some(c) = &*c.borrow() {
            return Ok(c.clone());
        }
        queue()?;
        let new = crate::timed("shine: compositor", Compositor::new)?;
        *c.borrow_mut() = Some(new.clone());
        Ok(new)
    })
}
fn white(a: f32) -> Color {
    Color { A: (a.clamp(0.0, 1.0) * 255.0).round() as u8, R: 255, G: 255, B: 255 }
}

/// Add the light, or change the tint of the part above the folder; the folder paints its own, below its letters.
pub fn put(h: HWND, tint: u8, liquid: bool) -> Result<()> {
    let dpi = unsafe { GetDpiForWindow(h) }.max(96);
    PIECES.with(|p| {
        let mut p = p.try_borrow_mut().map_err(|_| Error::from(E_FAIL))?;
        if p.get(&(h.0 as isize)).is_none_or(|p| p.dpi != dpi || p.liquid != liquid) {
            // The one before has to be gone first: a window has no room for two.
            p.remove(&(h.0 as isize));
            p.insert(h.0 as isize, make(h, dpi, liquid)?);
        }
        p.get(&(h.0 as isize)).map_or(Ok(()), |p| p.tint.SetColor(Color { A: tint, R: 0, G: 0, B: 0 }))
    })?;
    fit(h)
}
pub fn take(h: HWND) {
    let was = PIECES.with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.remove(&(h.0 as isize))));
    drop(was);
}
/// The window has another size.
pub fn fit(h: HWND) -> Result<()> {
    PIECES.with(|p| {
        let p = p.try_borrow().map_err(|_| Error::from(E_FAIL))?;
        let Some(p) = p.get(&(h.0 as isize)) else { return Ok(()) };
        let mut r = RECT::default();
        unsafe { GetClientRect(h, &mut r)? };
        p.shape.InsertVector2(h!("size"), Vector2 { X: r.right as f32, Y: r.bottom as f32 })?;
        p.shape.InsertScalar(h!("high"), unsafe { above(h) }.unwrap_or(0).clamp(0, r.bottom) as f32)?;
        // A window that fills the screen has no corners.
        let r = if unsafe { IsZoomed(h) }.as_bool() { 0.0 } else { 8.0 * p.dpi as f32 / 96.0 };
        p.shape.InsertScalar(h!("r"), r)
    })
}
/// Where the folder begins. What is higher up belongs to the tabs and the toolbar.
unsafe fn above(h: HWND) -> Option<i32> {
    let mut c = None;
    while let Ok(n) = FindWindowExW(Some(h), c, w!("ShellTabWindowClass"), None) {
        if IsWindowVisible(n).as_bool() {
            let mut r = RECT::default();
            GetWindowRect(n, &mut r).ok()?;
            let mut p = [POINT { x: r.left, y: r.top }];
            MapWindowPoints(None, Some(h), &mut p);
            return Some(p[0].y);
        }
        c = Some(n);
    }
    None
}

fn make(h: HWND, dpi: u32, liquid: bool) -> Result<Piece> {
    let c = compositor()?;
    let k = dpi as f32 / 96.0;
    let target =
        |top: bool| -> Result<(DesktopWindowTarget, ContainerVisual)> { Ok((unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, top)? }, c.CreateContainerVisual()?)) };
    let ((below, ground), (over, edge)) = (target(false)?, target(true)?);
    let shape = c.CreatePropertySet()?;
    shape.InsertVector2(h!("size"), Vector2::default())?;
    shape.InsertScalar(h!("high"), 0.0)?;
    shape.InsertScalar(h!("r"), 8.0 * k)?;
    let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
        let x = c.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &shape)?;
        Ok(x)
    };
    let all = h!("g.size");
    let line = |width: f32, brush: &CompositionBrush| -> Result<CompositionSpriteShape> {
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Size"), &expr(all)?)?;
        geo.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(g.r, g.r)"))?)?;
        let l = c.CreateSpriteShapeWithGeometry(&geo)?;
        l.SetStrokeThickness(width * k)?;
        l.SetStrokeBrush(brush)?;
        Ok(l)
    };
    for root in [&ground, &edge] {
        root.StartAnimation(h!("Size"), &expr(all)?)?;
        // Or the clicks meant for the search field and the address would end up here, and nobody could type there.
        root.SetIsHitTestVisible(false)?;
    }
    let sheet = |root: &ContainerVisual, size: &HSTRING, brush: &CompositionBrush| -> Result<()> {
        let v = c.CreateSpriteVisual()?;
        v.StartAnimation(h!("Size"), &expr(size)?)?;
        v.SetBrush(brush)?;
        root.Children()?.InsertAtTop(&v)
    };

    let tint = c.CreateColorBrush()?;
    sheet(&ground, h!("Vector2(g.size.X, g.high)"), &tint.cast()?)?;
    let shine = c.CreateLinearGradientBrush()?;
    shine.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
    for (at, a) in [(0.0, 0.13), (0.5, 0.04), (1.0, 0.0)] {
        shine.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, white(a))?)?;
    }
    sheet(&ground, h!("Vector2(g.size.X, g.high)"), &shine.cast()?)?;

    // As in a drop of water, what is behind runs together at the edge. Liquid glass has a real lens for that. Lines of many widths make a band that fades inwards.
    let band = c.CreateShapeVisual()?;
    band.StartAnimation(h!("Size"), &expr(all)?)?;
    let thin = c.CreateColorBrushWithColor(white(0.3))?.cast()?;
    for i in 1..=6 {
        band.Shapes()?.Append(&line(i as f32 * 2.6, &thin)?)?;
    }
    let mask = c.CreateVisualSurface()?;
    mask.SetSourceVisual(&band)?;
    mask.StartAnimation(h!("SourceSize"), &expr(all)?)?;
    let (b, m) = (CompositionEffectSourceParameter::Create(h!("behind"))?, CompositionEffectSourceParameter::Create(h!("band"))?);
    let light = Effect::saturation(b.cast::<IGraphicsEffectSource>()?, 1.9);
    let bent = c.CreateEffectFactory(&Effect::within(light.cast()?, m.cast()?))?.CreateBrush()?;
    bent.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
    bent.SetSourceParameter(h!("band"), &c.CreateSurfaceBrushWithSurface(&mask)?)?;
    if !liquid {
        sheet(&edge, all, &bent.cast()?)?;
    }

    // Brightest where the lamp shines on it, and where it leaves the glass on the other side.
    let rim = c.CreateShapeVisual()?;
    rim.StartAnimation(h!("Size"), &expr(all)?)?;
    if liquid {
        // Milk that gathers towards the edge.
        let thin = c.CreateColorBrushWithColor(white(0.02))?.cast()?;
        for i in 1..=8 {
            rim.Shapes()?.Append(&line(i as f32 * 2.2, &thin)?)?;
        }
    }
    let light: &[(f32, f32)] = if liquid { &[(3.0, 0.8)] } else { &[(14.0, 0.07), (7.0, 0.12), (3.0, 0.7)] };
    for &(width, much) in light {
        let g = c.CreateLinearGradientBrush()?;
        g.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
        for (stop, part) in [(0.0, 1.0), (0.34, 0.3), (0.66, 0.22), (1.0, 0.85)] {
            g.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(stop, white(much * part))?)?;
        }
        rim.Shapes()?.Append(&line(width, &g.cast()?)?)?;
    }
    // Windows works out shapes anew for every picture in which anything near them changes, so that whatever opened above a
    // folder window had half the pictures. A picture of them is kept as it is; the corners in it are only smooth when asked for.
    rim.SetBorderMode(CompositionBorderMode::Soft)?;
    let drawn = c.CreateVisualSurface()?;
    drawn.SetSourceVisual(&rim)?;
    drawn.StartAnimation(h!("SourceSize"), &expr(all)?)?;
    let drawn = c.CreateSurfaceBrushWithSurface(&drawn)?;
    drawn.SetStretch(CompositionStretch::Fill)?;
    sheet(&edge, all, &drawn.cast()?)?;
    below.SetRoot(&ground)?;
    over.SetRoot(&edge)?;
    say!("light for {h:?} at {dpi}");
    Ok(Piece { _targets: [below, over], shape, tint, dpi, liquid })
}
